//! Startup and crash logging. The release build has no console, so without this a
//! failure at launch just looks like the window flashing and closing.
//! Logs go to %APPDATA%\lol-helper\ (startup.log, crash.log).

use std::io::Write;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

pub fn log_dir() -> PathBuf {
    let base = std::env::var_os("APPDATA").map(PathBuf::from).unwrap_or_else(std::env::temp_dir);
    let dir = base.join("lol-helper");
    let _ = std::fs::create_dir_all(&dir);
    dir
}

fn stamp() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

/// Appends one line to startup.log.
pub fn log(line: &str) {
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(log_dir().join("startup.log")) {
        let _ = writeln!(f, "[{}] {}", stamp(), line);
    }
}

fn write_crash(text: &str) -> PathBuf {
    let path = log_dir().join("crash.log");
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&path) {
        let _ = writeln!(f, "[{}] v{} {}\n", stamp(), env!("CARGO_PKG_VERSION"), text);
    }
    path
}

#[cfg(windows)]
fn message_box(text: &str) {
    use windows::core::HSTRING;
    use windows::Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_ICONERROR, MB_OK};
    unsafe {
        MessageBoxW(None, &HSTRING::from(text), &HSTRING::from("LoL Helper"), MB_OK | MB_ICONERROR);
    }
}

#[cfg(not(windows))]
fn message_box(text: &str) {
    eprintln!("{text}");
}

/// Shows the error and saves it to crash.log.
pub fn fatal(text: &str) {
    let path = write_crash(text);
    log(&format!("FATAL {text}"));
    message_box(&format!(
        "LoL Helper 無法啟動：\n\n{text}\n\n錯誤紀錄已存到：\n{}\n請把這個檔案傳給開發者。",
        path.display()
    ));
}

/// Starts a fresh startup.log and records every panic. A panic on the main thread
/// ends the app, so that one is also shown in a message box.
pub fn install() {
    let _ = std::fs::write(log_dir().join("startup.log"), "");
    log(&format!("LoL Helper v{} starting, exe {:?}", env!("CARGO_PKG_VERSION"), std::env::current_exe().ok()));
    std::panic::set_hook(Box::new(|info| {
        let msg = info
            .payload()
            .downcast_ref::<&str>()
            .map(|s| s.to_string())
            .or_else(|| info.payload().downcast_ref::<String>().cloned())
            .unwrap_or_else(|| "unknown panic".into());
        let at = info.location().map(|l| format!("{}:{}", l.file(), l.line())).unwrap_or_default();
        let thread = std::thread::current().name().unwrap_or("?").to_string();
        let text = format!("panic on thread '{thread}' at {at}: {msg}");
        if thread == "main" {
            fatal(&text);
        } else {
            write_crash(&text);
            log(&text);
        }
    }));
}
