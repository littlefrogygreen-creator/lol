//! Screen capture of a rectangle in physical screen coordinates.
//!
//! Primary: DXGI Desktop Duplication. It reads what the monitor actually shows, so it
//! works in exclusive fullscreen as well as borderless/windowed (the old helper used
//! a screen BitBlt, which is why it required borderless mode).
//! Fallback: GDI BitBlt from the screen DC.

use helper_core::image::Bgra;
use windows::core::Interface;
use windows::Win32::Foundation::{HMODULE, HWND};
use windows::Win32::Graphics::Direct3D::D3D_DRIVER_TYPE_UNKNOWN;
use windows::Win32::Graphics::Direct3D11::{
    D3D11CreateDevice, ID3D11Device, ID3D11DeviceContext, ID3D11Texture2D, D3D11_BOX,
    D3D11_CPU_ACCESS_READ, D3D11_CREATE_DEVICE_BGRA_SUPPORT, D3D11_MAPPED_SUBRESOURCE,
    D3D11_MAP_READ, D3D11_SDK_VERSION, D3D11_TEXTURE2D_DESC, D3D11_USAGE_STAGING,
};
use windows::Win32::Graphics::Dxgi::Common::{DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_SAMPLE_DESC};
use windows::Win32::Graphics::Dxgi::{
    CreateDXGIFactory1, IDXGIAdapter1, IDXGIFactory1, IDXGIOutput1, IDXGIOutputDuplication,
    IDXGIResource, DXGI_ERROR_ACCESS_LOST, DXGI_ERROR_WAIT_TIMEOUT, DXGI_OUTDUPL_FRAME_INFO,
};
use windows::Win32::Graphics::Gdi::{
    BitBlt, CreateCompatibleBitmap, CreateCompatibleDC, DeleteDC, DeleteObject, GetDC, GetDIBits,
    MonitorFromPoint, ReleaseDC, SelectObject, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, CAPTUREBLT,
    DIB_RGB_COLORS, HMONITOR, MONITOR_DEFAULTTONEAREST, SRCCOPY,
};
use windows::Win32::Foundation::POINT;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

struct Dda {
    device: ID3D11Device,
    context: ID3D11DeviceContext,
    dup: IDXGIOutputDuplication,
    monitor: HMONITOR,
    /// Desktop coordinates of the duplicated output.
    origin: (i32, i32),
    size: (i32, i32),
    staging: Option<(ID3D11Texture2D, i32, i32)>,
    last: Option<(Rect, Bgra)>,
    has_frame: bool,
}

pub struct Capturer {
    wgc: Option<super::wgc::WindowCapture>,
    wgc_error: Option<String>,
    wgc_retry_at: std::time::Instant,
    dda: Option<Dda>,
    dda_error: Option<String>,
    dda_retry_at: std::time::Instant,
    pub method: &'static str,
}

fn monitor_of(r: Rect) -> HMONITOR {
    unsafe {
        MonitorFromPoint(
            POINT { x: r.x + r.w / 2, y: r.y + r.h / 2 },
            MONITOR_DEFAULTTONEAREST,
        )
    }
}

impl Dda {
    fn create(monitor: HMONITOR) -> windows::core::Result<Self> {
        unsafe {
            let factory: IDXGIFactory1 = CreateDXGIFactory1()?;
            let mut i = 0;
            loop {
                let adapter: IDXGIAdapter1 = factory.EnumAdapters1(i)?;
                i += 1;
                let mut j = 0;
                while let Ok(output) = adapter.EnumOutputs(j) {
                    j += 1;
                    let desc = output.GetDesc()?;
                    if desc.Monitor != monitor {
                        continue;
                    }
                    let mut device = None;
                    let mut context = None;
                    D3D11CreateDevice(
                        &adapter,
                        D3D_DRIVER_TYPE_UNKNOWN,
                        HMODULE::default(),
                        D3D11_CREATE_DEVICE_BGRA_SUPPORT,
                        None,
                        D3D11_SDK_VERSION,
                        Some(&mut device),
                        None,
                        Some(&mut context),
                    )?;
                    let device = device.unwrap();
                    let context = context.unwrap();
                    let output1: IDXGIOutput1 = output.cast()?;
                    let dup = output1.DuplicateOutput(&device)?;
                    let r = desc.DesktopCoordinates;
                    return Ok(Self {
                        device,
                        context,
                        dup,
                        monitor,
                        origin: (r.left, r.top),
                        size: (r.right - r.left, r.bottom - r.top),
                        staging: None,
                        last: None,
                        has_frame: false,
                    });
                }
            }
        }
    }

    fn staging(&mut self, w: i32, h: i32) -> windows::core::Result<ID3D11Texture2D> {
        if let Some((t, sw, sh)) = &self.staging {
            if *sw == w && *sh == h {
                return Ok(t.clone());
            }
        }
        let desc = D3D11_TEXTURE2D_DESC {
            Width: w as u32,
            Height: h as u32,
            MipLevels: 1,
            ArraySize: 1,
            Format: DXGI_FORMAT_B8G8R8A8_UNORM,
            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            Usage: D3D11_USAGE_STAGING,
            BindFlags: 0,
            CPUAccessFlags: D3D11_CPU_ACCESS_READ.0 as u32,
            MiscFlags: 0,
        };
        let mut tex = None;
        unsafe { self.device.CreateTexture2D(&desc, None, Some(&mut tex))? };
        let tex = tex.unwrap();
        self.staging = Some((tex.clone(), w, h));
        Ok(tex)
    }

    /// Returns Ok(None) when nothing changed since the last frame and we have no cache.
    fn grab(&mut self, r: Rect) -> windows::core::Result<Option<Bgra>> {
        // clamp to the output
        let lx = (r.x - self.origin.0).max(0);
        let ly = (r.y - self.origin.1).max(0);
        let w = r.w.min(self.size.0 - lx);
        let h = r.h.min(self.size.1 - ly);
        if w <= 0 || h <= 0 {
            return Ok(None);
        }
        let local = Rect { x: lx, y: ly, w, h };
        unsafe {
            let mut info = DXGI_OUTDUPL_FRAME_INFO::default();
            let mut res: Option<IDXGIResource> = None;
            // First frame: wait a bit longer, later frames: just poll.
            let timeout = if self.has_frame { 0 } else { 200 };
            match self.dup.AcquireNextFrame(timeout, &mut info, &mut res) {
                Ok(()) => {}
                Err(e) if e.code() == DXGI_ERROR_WAIT_TIMEOUT => {
                    // Screen unchanged: reuse the cached crop if it is the same rect.
                    if let Some((lr, img)) = &self.last {
                        if *lr == local {
                            return Ok(Some(img.clone()));
                        }
                    }
                    if !self.has_frame {
                        return Ok(None);
                    }
                    // Rect changed but the screen did not: copy from the previous desktop
                    // image is not possible, so wait for the next frame.
                    let r = self.dup.AcquireNextFrame(500, &mut info, &mut res);
                    if let Err(e) = r {
                        if e.code() == DXGI_ERROR_WAIT_TIMEOUT {
                            return Ok(None);
                        }
                        return Err(e);
                    }
                }
                Err(e) => return Err(e),
            }
            let result = (|| -> windows::core::Result<Bgra> {
                let res = res.ok_or_else(|| windows::core::Error::from(DXGI_ERROR_ACCESS_LOST))?;
                let tex: ID3D11Texture2D = res.cast()?;
                let staging = self.staging(w, h)?;
                let bx = D3D11_BOX {
                    left: lx as u32,
                    top: ly as u32,
                    front: 0,
                    right: (lx + w) as u32,
                    bottom: (ly + h) as u32,
                    back: 1,
                };
                self.context.CopySubresourceRegion(&staging, 0, 0, 0, 0, &tex, 0, Some(&bx));
                let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
                self.context.Map(&staging, 0, D3D11_MAP_READ, 0, Some(&mut mapped))?;
                let pitch = mapped.RowPitch as usize;
                let src = std::slice::from_raw_parts(mapped.pData as *const u8, pitch * h as usize);
                let mut data = Vec::with_capacity((w * h * 4) as usize);
                for row in 0..h as usize {
                    data.extend_from_slice(&src[row * pitch..row * pitch + w as usize * 4]);
                }
                self.context.Unmap(&staging, 0);
                Ok(Bgra::new(w as usize, h as usize, data))
            })();
            let _ = self.dup.ReleaseFrame();
            let img = result?;
            self.has_frame = true;
            self.last = Some((local, img.clone()));
            Ok(Some(img))
        }
    }
}

fn gdi_grab(r: Rect) -> Option<Bgra> {
    if r.w <= 0 || r.h <= 0 {
        return None;
    }
    unsafe {
        let screen = GetDC(None);
        if screen.is_invalid() {
            return None;
        }
        let mem = CreateCompatibleDC(Some(screen));
        let bmp = CreateCompatibleBitmap(screen, r.w, r.h);
        let old = SelectObject(mem, bmp.into());
        let ok = BitBlt(mem, 0, 0, r.w, r.h, Some(screen), r.x, r.y, SRCCOPY | CAPTUREBLT).is_ok();
        let mut bmi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: r.w,
                biHeight: -r.h,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut data = vec![0u8; (r.w * r.h * 4) as usize];
        let lines = GetDIBits(
            mem,
            bmp,
            0,
            r.h as u32,
            Some(data.as_mut_ptr() as *mut _),
            &mut bmi,
            DIB_RGB_COLORS,
        );
        SelectObject(mem, old);
        let _ = DeleteObject(bmp.into());
        let _ = DeleteDC(mem);
        ReleaseDC(None, screen);
        if !ok || lines == 0 {
            return None;
        }
        Some(Bgra::new(r.w as usize, r.h as usize, data))
    }
}

impl Capturer {
    pub fn new() -> Self {
        Self {
            wgc: None,
            wgc_error: None,
            wgc_retry_at: std::time::Instant::now(),
            dda: None,
            dda_error: None,
            dda_retry_at: std::time::Instant::now(),
            method: "-",
        }
    }

    pub fn last_error(&self) -> Option<String> {
        if self.method == "WGC" {
            return None;
        }
        match (&self.wgc_error, &self.dda_error) {
            (Some(a), Some(b)) => Some(format!("{a}; {b}")),
            (a, b) => a.clone().or(b.clone()),
        }
    }

    /// Capture part of the game window. Prefers capturing the window itself (nothing on
    /// top of it can get in the way); falls back to a screen capture. Returns the image
    /// and whether it came from the window itself (`false`: other windows may be in it).
    pub fn grab_game(&mut self, game_hwnd: isize, r: Rect, allow_window: bool) -> Option<(Bgra, bool)> {
        use std::time::{Duration, Instant};
        if allow_window {
            if self.wgc.as_ref().map(|w| w.hwnd != game_hwnd).unwrap_or(false) {
                self.wgc = None;
            }
            // No new frames for a while (a game always redraws): restart the capture.
            if self.wgc.as_ref().map(|w| w.last_frame_at.elapsed() > Duration::from_secs(5)).unwrap_or(false)
                && Instant::now() >= self.wgc_retry_at
            {
                self.wgc = None;
            }
            if self.wgc.is_none() && Instant::now() >= self.wgc_retry_at {
                match super::wgc::WindowCapture::new(game_hwnd) {
                    Ok(w) => {
                        self.wgc = Some(w);
                        self.wgc_error = None;
                    }
                    Err(e) => self.wgc_error = Some(format!("Window capture: {e}")),
                }
                self.wgc_retry_at = Instant::now() + Duration::from_secs(5);
            }
            if let Some(w) = self.wgc.as_mut() {
                match w.grab(r) {
                    Ok(Some(img)) => {
                        self.method = "WGC";
                        return Some((img, true));
                    }
                    Ok(None) => {}
                    Err(e) => {
                        self.wgc_error = Some(format!("Window capture: {e}"));
                        self.wgc = None;
                    }
                }
            }
        } else {
            self.wgc = None;
        }
        self.grab(r).map(|img| (img, false))
    }

    pub fn grab(&mut self, r: Rect) -> Option<Bgra> {
        let monitor = monitor_of(r);
        if self.dda.as_ref().map(|d| d.monitor != monitor).unwrap_or(false) {
            self.dda = None;
        }
        if self.dda.is_none() && std::time::Instant::now() >= self.dda_retry_at {
            match Dda::create(monitor) {
                Ok(d) => {
                    self.dda = Some(d);
                    self.dda_error = None;
                }
                Err(e) => {
                    self.dda_error = Some(format!("Desktop Duplication: {e}"));
                    self.dda_retry_at = std::time::Instant::now() + std::time::Duration::from_secs(5);
                }
            }
        }
        if let Some(d) = self.dda.as_mut() {
            match d.grab(r) {
                Ok(Some(img)) => {
                    self.method = "DXGI";
                    return Some(img);
                }
                Ok(None) => return None,
                Err(e) => {
                    // ACCESS_LOST happens on mode switches (alt-tab in fullscreen etc.)
                    if e.code() != DXGI_ERROR_ACCESS_LOST {
                        self.dda_error = Some(format!("Desktop Duplication: {e}"));
                    }
                    self.dda = None;
                    self.dda_retry_at = std::time::Instant::now() + std::time::Duration::from_millis(500);
                }
            }
        }
        let img = gdi_grab(r);
        if img.is_some() {
            self.method = "GDI";
        }
        img
    }
}

#[allow(dead_code)]
fn _assert_hwnd_send(_: HWND) {}
