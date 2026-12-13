//! Self-update from GitHub Releases.
//!
//! The release repository (`owner/name`) is baked in at compile time through the
//! `LH_UPDATE_REPO` environment variable (CI sets it). Builds without it never
//! check for updates. An update downloads the new `LoLHelper.exe`, verifies its
//! minisign signature, swaps it in next to the running exe and restarts.

use helper_core::update::{self, Release};
use serde::Serialize;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager};

const REPO: Option<&str> = option_env!("LH_UPDATE_REPO");
const CHECK_EVERY: Duration = Duration::from_secs(6 * 60 * 60);

#[derive(Default)]
pub struct UpdateState {
    last: Mutex<Option<UpdateInfo>>,
    installing: AtomicBool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateInfo {
    pub current: String,
    pub repo: Option<String>,
    pub available: bool,
    pub latest: Option<Release>,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct Progress {
    stage: &'static str,
    percent: u32,
}

fn client() -> Result<reqwest::Client, String> {
    reqwest::Client::builder()
        .user_agent(concat!("LoLHelper/", env!("CARGO_PKG_VERSION")))
        .timeout(Duration::from_secs(120))
        .build()
        .map_err(|e| e.to_string())
}

fn current_version(app: &AppHandle) -> String {
    app.package_info().version.to_string()
}

async fn fetch_latest(repo: &str) -> Result<Release, String> {
    let url = format!("https://api.github.com/repos/{repo}/releases/latest");
    let resp = client()?
        .get(&url)
        .header("Accept", "application/vnd.github+json")
        .send()
        .await
        .map_err(|e| format!("無法連線到更新伺服器：{e}"))?;
    match resp.status().as_u16() {
        200 => {}
        404 => return Err("還沒有發佈任何版本".into()),
        403 | 429 => return Err("檢查太頻繁，請稍後再試".into()),
        s => return Err(format!("更新伺服器回應 {s}")),
    }
    let v: serde_json::Value = resp.json().await.map_err(|e| e.to_string())?;
    update::parse_release(&v)
}

pub async fn check(app: &AppHandle) -> UpdateInfo {
    let current = current_version(app);
    let mut info = UpdateInfo { current: current.clone(), repo: REPO.map(str::to_string), available: false, latest: None, error: None };
    match REPO {
        None => info.error = Some("這個版本沒有設定更新來源".into()),
        Some(repo) => match fetch_latest(repo).await {
            Ok(r) => {
                info.available = update::is_newer(&r.version, &current);
                info.latest = Some(r);
            }
            Err(e) => info.error = Some(e),
        },
    }
    if let Some(state) = app.try_state::<UpdateState>() {
        *state.last.lock().unwrap() = Some(info.clone());
    }
    info
}

#[tauri::command]
pub async fn check_update(app: AppHandle) -> Result<UpdateInfo, String> {
    let info = check(&app).await;
    if info.available {
        let _ = app.emit("helper:update", &info);
    }
    Ok(info)
}

#[tauri::command]
pub fn get_update_info(app: AppHandle, state: tauri::State<'_, UpdateState>) -> UpdateInfo {
    state.last.lock().unwrap().clone().unwrap_or(UpdateInfo {
        current: current_version(&app),
        repo: REPO.map(str::to_string),
        available: false,
        latest: None,
        error: None,
    })
}

fn sibling(exe: &Path, ext: &str) -> PathBuf {
    let mut p = exe.as_os_str().to_owned();
    p.push(ext);
    PathBuf::from(p)
}

/// Removes the previous exe left behind by an update (it is locked until that process exits).
pub fn cleanup_previous() {
    if let Ok(exe) = std::env::current_exe() {
        for ext in [".old", ".new"] {
            let _ = std::fs::remove_file(sibling(&exe, ext));
        }
    }
}

async fn download(app: &AppHandle, url: &str) -> Result<Vec<u8>, String> {
    let mut resp = client()?
        .get(url)
        .send()
        .await
        .and_then(|r| r.error_for_status())
        .map_err(|e| format!("下載失敗：{e}"))?;
    let total = resp.content_length().unwrap_or(0);
    let mut buf = Vec::with_capacity(total as usize);
    let mut last = u32::MAX;
    while let Some(chunk) = resp.chunk().await.map_err(|e| format!("下載中斷：{e}"))? {
        buf.extend_from_slice(&chunk);
        if total > 0 {
            let pct = (buf.len() as u64 * 100 / total) as u32;
            if pct != last {
                last = pct;
                let _ = app.emit("helper:update-progress", Progress { stage: "download", percent: pct });
            }
        }
    }
    Ok(buf)
}

#[tauri::command]
pub async fn install_update(app: AppHandle, state: tauri::State<'_, UpdateState>) -> Result<(), String> {
    if state.installing.swap(true, Ordering::SeqCst) {
        return Err("正在更新中".into());
    }
    let result = install(&app).await;
    state.installing.store(false, Ordering::SeqCst);
    result
}

async fn install(app: &AppHandle) -> Result<(), String> {
    if !cfg!(windows) {
        return Err("自動更新只支援 Windows".into());
    }
    let repo = REPO.ok_or("這個版本沒有設定更新來源")?;
    let release = fetch_latest(repo).await?;
    if !update::is_newer(&release.version, &current_version(app)) {
        return Err("已經是最新版本".into());
    }

    let sig = String::from_utf8(download(app, &release.sig_url).await?).map_err(|e| e.to_string())?;
    let bytes = download(app, &release.exe_url).await?;
    let _ = app.emit("helper:update-progress", Progress { stage: "verify", percent: 100 });
    update::verify(update::PUBLIC_KEY, &sig, &bytes)?;

    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let new = sibling(&exe, ".new");
    let old = sibling(&exe, ".old");
    std::fs::write(&new, &bytes).map_err(|e| format!("無法寫入新版本（資料夾可能沒有寫入權限）：{e}"))?;
    let _ = std::fs::remove_file(&old);
    // Windows lets a running exe be renamed, just not overwritten.
    std::fs::rename(&exe, &old).map_err(|e| format!("無法替換程式：{e}"))?;
    if let Err(e) = std::fs::rename(&new, &exe) {
        let _ = std::fs::rename(&old, &exe);
        return Err(format!("無法替換程式：{e}"));
    }

    let _ = app.emit("helper:update-progress", Progress { stage: "restart", percent: 100 });
    relaunch(&exe)?;
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(Duration::from_millis(400)).await;
        app.exit(0);
    });
    Ok(())
}

#[cfg(windows)]
fn relaunch(exe: &Path) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    // Wait ~2 s so this process has exited (and saved its window state) before the new one starts.
    std::process::Command::new("cmd")
        .raw_arg(format!("/C ping -n 3 127.0.0.1 >nul & start \"\" \"{}\"", exe.display()))
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("無法重新啟動：{e}"))
}

#[cfg(not(windows))]
fn relaunch(_exe: &Path) -> Result<(), String> {
    Err("自動更新只支援 Windows".into())
}

/// Checks shortly after launch and then every few hours; emits `helper:update` when a newer version exists.
pub fn start(app: AppHandle) {
    cleanup_previous();
    if REPO.is_none() {
        return;
    }
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(Duration::from_secs(8)).await;
        loop {
            let info = check(&app).await;
            if info.available {
                let _ = app.emit("helper:update", &info);
            }
            tokio::time::sleep(CHECK_EVERY).await;
        }
    });
}
