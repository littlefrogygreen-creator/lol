use std::path::PathBuf;
use windows::Win32::Foundation::{CloseHandle, MAX_PATH};
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS,
};
use windows::Win32::System::Threading::{
    OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
};

fn processes() -> Vec<(u32, String)> {
    let mut out = Vec::new();
    unsafe {
        let Ok(snap) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else {
            return out;
        };
        let mut entry = PROCESSENTRY32W {
            dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };
        if Process32FirstW(snap, &mut entry).is_ok() {
            loop {
                let len = entry.szExeFile.iter().position(|c| *c == 0).unwrap_or(entry.szExeFile.len());
                out.push((entry.th32ProcessID, String::from_utf16_lossy(&entry.szExeFile[..len])));
                if Process32NextW(snap, &mut entry).is_err() {
                    break;
                }
            }
        }
        let _ = CloseHandle(snap);
    }
    out
}

fn image_path(pid: u32) -> Option<PathBuf> {
    unsafe {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut buf = [0u16; MAX_PATH as usize * 2];
        let mut len = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, windows::core::PWSTR(buf.as_mut_ptr()), &mut len);
        let _ = CloseHandle(h);
        ok.ok()?;
        Some(PathBuf::from(String::from_utf16_lossy(&buf[..len as usize])))
    }
}

pub fn is_running(names: &[&str]) -> bool {
    processes()
        .iter()
        .any(|(_, n)| names.iter().any(|x| n.eq_ignore_ascii_case(x)))
}

/// Folders of running League client processes (where the lockfile lives).
pub fn league_client_dirs() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    for (pid, name) in processes() {
        if name.eq_ignore_ascii_case("LeagueClientUx.exe") || name.eq_ignore_ascii_case("LeagueClient.exe") {
            if let Some(dir) = image_path(pid).and_then(|p| p.parent().map(|d| d.to_path_buf())) {
                if !dirs.contains(&dir) {
                    dirs.push(dir);
                }
            }
        }
    }
    dirs
}

/// League install folders (client and game processes).
pub fn league_install_dirs() -> Vec<PathBuf> {
    let mut dirs = league_client_dirs();
    for (pid, name) in processes() {
        if name.eq_ignore_ascii_case("League of Legends.exe") {
            // <root>/Game/League of Legends.exe
            if let Some(root) = image_path(pid).and_then(|p| p.parent()?.parent().map(|d| d.to_path_buf())) {
                if !dirs.contains(&root) {
                    dirs.push(root);
                }
            }
        }
    }
    dirs
}

/// Window mode from `<root>/Config/game.cfg`: 0 fullscreen, 1 windowed, 2 borderless.
pub fn game_window_mode() -> Option<u8> {
    for dir in league_install_dirs() {
        let Ok(cfg) = std::fs::read_to_string(dir.join("Config").join("game.cfg")) else { continue };
        for line in cfg.lines() {
            if let Some(v) = line.trim().strip_prefix("WindowMode=") {
                return v.trim().parse().ok();
            }
        }
    }
    None
}
