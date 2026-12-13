//! The game window and overlay window styling.
use windows::core::w;
use windows::core::BOOL;
use windows::Win32::Foundation::{HWND, LPARAM, POINT, RECT};
use windows::Win32::Graphics::Gdi::ClientToScreen;
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, FindWindowW, GetClientRect, GetWindowRect, GetForegroundWindow, GetWindowThreadProcessId, IsIconic,
    IsWindowVisible, SetWindowDisplayAffinity, SetWindowPos, WDA_EXCLUDEFROMCAPTURE, WDA_NONE, HWND_TOPMOST, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE,
};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GameWindow {
    pub hwnd: isize,
    /// Client area in physical screen pixels.
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    pub minimized: bool,
}

/// The in-game window ("League of Legends (TM) Client", class RiotWindowClass).
pub fn find_game_window() -> Option<GameWindow> {
    unsafe {
        let hwnd = FindWindowW(w!("RiotWindowClass"), None).ok()?;
        if hwnd.is_invalid() || !IsWindowVisible(hwnd).as_bool() {
            return None;
        }
        let minimized = IsIconic(hwnd).as_bool();
        let mut rc = RECT::default();
        GetClientRect(hwnd, &mut rc).ok()?;
        let mut pt = POINT { x: 0, y: 0 };
        let _ = ClientToScreen(hwnd, &mut pt);
        Some(GameWindow {
            hwnd: hwnd.0 as isize,
            x: pt.x,
            y: pt.y,
            w: rc.right - rc.left,
            h: rc.bottom - rc.top,
            minimized,
        })
    }
}

/// True if the foreground window is the game or one of our own windows.
pub fn game_or_self_focused(game: Option<&GameWindow>) -> bool {
    unsafe {
        let fg = GetForegroundWindow();
        if fg.is_invalid() {
            return false;
        }
        if let Some(g) = game {
            if fg.0 as isize == g.hwnd {
                return true;
            }
        }
        let mut pid = 0u32;
        GetWindowThreadProcessId(fg, Some(&mut pid));
        pid == std::process::id()
    }
}

/// Re-assert topmost without activating (games sometimes push themselves above).
pub fn bump_topmost(hwnd: isize) {
    unsafe {
        let _ = SetWindowPos(
            HWND(hwnd as *mut _),
            Some(HWND_TOPMOST),
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
        );
    }
}

struct AboveGame {
    game: isize,
    pid: u32,
    found: Vec<(isize, (i32, i32, i32, i32))>,
}

unsafe extern "system" fn collect_above(hwnd: HWND, lparam: LPARAM) -> BOOL {
    let st = &mut *(lparam.0 as *mut AboveGame);
    if hwnd.0 as isize == st.game {
        return BOOL(0); // reached the game: everything after it is underneath
    }
    if !IsWindowVisible(hwnd).as_bool() || IsIconic(hwnd).as_bool() {
        return BOOL(1);
    }
    let mut pid = 0u32;
    GetWindowThreadProcessId(hwnd, Some(&mut pid));
    if pid == st.pid {
        let mut rc = RECT::default();
        if GetWindowRect(hwnd, &mut rc).is_ok() && rc.right > rc.left && rc.bottom > rc.top {
            st.found.push((hwnd.0 as isize, (rc.left, rc.top, rc.right - rc.left, rc.bottom - rc.top)));
        }
    }
    BOOL(1)
}

/// Our own windows (handle, screen rectangle) that are drawn on top of the game window.
/// Screen capture sees them, so they must be cut out before reading the chat.
pub fn own_windows_above(game_hwnd: isize) -> Vec<(isize, (i32, i32, i32, i32))> {
    let mut st = AboveGame { game: game_hwnd, pid: std::process::id(), found: Vec::new() };
    unsafe {
        // EnumWindows walks top-level windows from the top of the Z order down.
        let _ = EnumWindows(Some(collect_above), LPARAM(&mut st as *mut AboveGame as isize));
    }
    st.found
}

/// Leave a window out of screen captures (Windows 10 2004+); the capture then shows what
/// is underneath. Returns false where that is not supported.
pub fn exclude_from_capture(hwnd: isize, exclude: bool) -> bool {
    let mode = if exclude { WDA_EXCLUDEFROMCAPTURE } else { WDA_NONE };
    unsafe { SetWindowDisplayAffinity(HWND(hwnd as *mut _), mode).is_ok() }
}
