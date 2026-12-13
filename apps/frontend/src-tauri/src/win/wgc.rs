//! Capture of the game window itself with Windows.Graphics.Capture (Windows 10 1903+).
//!
//! Unlike a screen capture this sees only the game's own pixels: Discord, YouTube, the
//! helper's own windows or anything else on top of the chat do not get in the way.
//! Works for borderless and windowed mode (exclusive fullscreen is handled by the
//! screen-capture fallback).

use super::capture::Rect;
use helper_core::image::Bgra;
use std::time::{Duration, Instant};
use windows::core::Interface;
use windows::Graphics::Capture::{Direct3D11CaptureFramePool, GraphicsCaptureItem, GraphicsCaptureSession};
use windows::Graphics::DirectX::Direct3D11::IDirect3DDevice;
use windows::Graphics::DirectX::DirectXPixelFormat;
use windows::Graphics::SizeInt32;
use windows::Win32::Foundation::{HMODULE, HWND, RECT};
use windows::Win32::Graphics::Direct3D::D3D_DRIVER_TYPE_HARDWARE;
use windows::Win32::Graphics::Direct3D11::{
    D3D11CreateDevice, ID3D11Device, ID3D11DeviceContext, ID3D11Texture2D, D3D11_BOX,
    D3D11_CPU_ACCESS_READ, D3D11_CREATE_DEVICE_BGRA_SUPPORT, D3D11_MAPPED_SUBRESOURCE,
    D3D11_MAP_READ, D3D11_SDK_VERSION, D3D11_TEXTURE2D_DESC, D3D11_USAGE_DEFAULT,
    D3D11_USAGE_STAGING,
};
use windows::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_EXTENDED_FRAME_BOUNDS};
use windows::Win32::Graphics::Dxgi::IDXGIDevice;
use windows::Win32::System::WinRT::Direct3D11::{
    CreateDirect3D11DeviceFromDXGIDevice, IDirect3DDxgiInterfaceAccess,
};
use windows::Win32::System::WinRT::Graphics::Capture::IGraphicsCaptureItemInterop;

const FORMAT: DirectXPixelFormat = DirectXPixelFormat::B8G8R8A8UIntNormalized;

pub struct WindowCapture {
    pub hwnd: isize,
    device: ID3D11Device,
    context: ID3D11DeviceContext,
    winrt_device: IDirect3DDevice,
    _item: GraphicsCaptureItem,
    pool: Direct3D11CaptureFramePool,
    session: GraphicsCaptureSession,
    pool_size: SizeInt32,
    /// Copy of the newest frame, and the size of its content.
    latest: Option<(ID3D11Texture2D, i32, i32)>,
    staging: Option<(ID3D11Texture2D, i32, i32)>,
    pub last_frame_at: Instant,
}

impl Drop for WindowCapture {
    fn drop(&mut self) {
        let _ = self.session.Close();
        let _ = self.pool.Close();
    }
}

impl WindowCapture {
    pub fn new(hwnd: isize) -> windows::core::Result<Self> {
        if !GraphicsCaptureSession::IsSupported().unwrap_or(false) {
            return Err(windows::core::Error::new(
                windows::Win32::Foundation::E_NOTIMPL,
                "Windows.Graphics.Capture not supported",
            ));
        }
        unsafe {
            let mut device = None;
            let mut context = None;
            D3D11CreateDevice(
                None,
                D3D_DRIVER_TYPE_HARDWARE,
                HMODULE::default(),
                D3D11_CREATE_DEVICE_BGRA_SUPPORT,
                None,
                D3D11_SDK_VERSION,
                Some(&mut device),
                None,
                Some(&mut context),
            )?;
            let device: ID3D11Device = device.unwrap();
            let context = context.unwrap();
            let dxgi: IDXGIDevice = device.cast()?;
            let winrt_device: IDirect3DDevice = CreateDirect3D11DeviceFromDXGIDevice(&dxgi)?.cast()?;

            let interop = windows::core::factory::<GraphicsCaptureItem, IGraphicsCaptureItemInterop>()?;
            let item: GraphicsCaptureItem = interop.CreateForWindow(HWND(hwnd as *mut _))?;
            let size = item.Size()?;
            let pool = Direct3D11CaptureFramePool::CreateFreeThreaded(&winrt_device, FORMAT, 2, size)?;
            let session = pool.CreateCaptureSession(&item)?;
            // Both are optional (newer Windows); ignore failures.
            let _ = session.SetIsCursorCaptureEnabled(false);
            let _ = session.SetIsBorderRequired(false);
            session.StartCapture()?;
            Ok(Self {
                hwnd,
                device,
                context,
                winrt_device,
                _item: item,
                pool,
                session,
                pool_size: size,
                latest: None,
                staging: None,
                last_frame_at: Instant::now(),
            })
        }
    }

    fn texture(
        &self,
        w: i32,
        h: i32,
        staging: bool,
    ) -> windows::core::Result<ID3D11Texture2D> {
        let desc = D3D11_TEXTURE2D_DESC {
            Width: w as u32,
            Height: h as u32,
            MipLevels: 1,
            ArraySize: 1,
            Format: windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM,
            SampleDesc: windows::Win32::Graphics::Dxgi::Common::DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            Usage: if staging { D3D11_USAGE_STAGING } else { D3D11_USAGE_DEFAULT },
            BindFlags: 0,
            CPUAccessFlags: if staging { D3D11_CPU_ACCESS_READ.0 as u32 } else { 0 },
            MiscFlags: 0,
        };
        let mut tex = None;
        unsafe { self.device.CreateTexture2D(&desc, None, Some(&mut tex))? };
        Ok(tex.unwrap())
    }

    /// Take the newest frame from the pool (if any) and keep a copy of it.
    fn pump(&mut self) -> windows::core::Result<bool> {
        let mut newest = None;
        while let Ok(f) = self.pool.TryGetNextFrame() {
            if let Some(old) = newest.replace(f) {
                let _ = old.Close();
            }
        }
        let Some(frame) = newest else { return Ok(false) };
        let result = (|| -> windows::core::Result<()> {
            let size = frame.ContentSize()?;
            let access: IDirect3DDxgiInterfaceAccess = frame.Surface()?.cast()?;
            let tex: ID3D11Texture2D = unsafe { access.GetInterface()? };
            let mut desc = D3D11_TEXTURE2D_DESC::default();
            unsafe { tex.GetDesc(&mut desc) };
            let (tw, th) = (desc.Width as i32, desc.Height as i32);
            let reuse = matches!(&self.latest, Some((_, w, h)) if *w == tw && *h == th);
            if !reuse {
                let t = self.texture(tw, th, false)?;
                self.latest = Some((t, tw, th));
            }
            let (latest, _, _) = self.latest.as_ref().unwrap();
            unsafe { self.context.CopyResource(latest, &tex) };
            // Keep the content size (the texture can be larger after a resize).
            if let Some(l) = self.latest.as_mut() {
                l.1 = size.Width.min(tw);
                l.2 = size.Height.min(th);
            }
            if size.Width != self.pool_size.Width || size.Height != self.pool_size.Height {
                self.pool.Recreate(&self.winrt_device, FORMAT, 2, size)?;
                self.pool_size = size;
            }
            Ok(())
        })();
        let _ = frame.Close();
        result?;
        self.last_frame_at = Instant::now();
        Ok(true)
    }

    /// Grab `r` (physical screen coordinates, inside the game window).
    pub fn grab(&mut self, r: Rect) -> windows::core::Result<Option<Bgra>> {
        let mut got = self.pump()?;
        if self.latest.is_none() {
            // Right after starting, the first frame takes a moment.
            let t0 = Instant::now();
            while !got && t0.elapsed() < Duration::from_millis(400) {
                std::thread::sleep(Duration::from_millis(20));
                got = self.pump()?;
            }
        }
        let Some((latest, cw, ch)) = self.latest.clone() else { return Ok(None) };

        // The capture covers the window's visible frame; find where `r` sits in it.
        let mut fb = RECT::default();
        unsafe {
            DwmGetWindowAttribute(
                HWND(self.hwnd as *mut _),
                DWMWA_EXTENDED_FRAME_BOUNDS,
                &mut fb as *mut RECT as *mut _,
                std::mem::size_of::<RECT>() as u32,
            )?;
        }
        let lx = (r.x - fb.left).max(0);
        let ly = (r.y - fb.top).max(0);
        let w = r.w.min(cw - lx);
        let h = r.h.min(ch - ly);
        if w <= 0 || h <= 0 {
            return Ok(None);
        }
        let reuse = matches!(&self.staging, Some((_, sw, sh)) if *sw == w && *sh == h);
        if !reuse {
            let t = self.texture(w, h, true)?;
            self.staging = Some((t, w, h));
        }
        let staging = self.staging.as_ref().unwrap().0.clone();
        unsafe {
            let bx = D3D11_BOX {
                left: lx as u32,
                top: ly as u32,
                front: 0,
                right: (lx + w) as u32,
                bottom: (ly + h) as u32,
                back: 1,
            };
            self.context.CopySubresourceRegion(&staging, 0, 0, 0, 0, &latest, 0, Some(&bx));
            let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
            self.context.Map(&staging, 0, D3D11_MAP_READ, 0, Some(&mut mapped))?;
            let pitch = mapped.RowPitch as usize;
            let src = std::slice::from_raw_parts(mapped.pData as *const u8, pitch * h as usize);
            let mut data = Vec::with_capacity((w * h * 4) as usize);
            for row in 0..h as usize {
                data.extend_from_slice(&src[row * pitch..row * pitch + w as usize * 4]);
            }
            self.context.Unmap(&staging, 0);
            Ok(Some(Bgra::new(w as usize, h as usize, data)))
        }
    }
}
