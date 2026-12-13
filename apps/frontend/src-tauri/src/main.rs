#![cfg_attr(
    all(not(debug_assertions), target_os = "windows"),
    windows_subsystem = "windows"
)]

mod config;
mod crash;
mod helper;
mod hotkeys;
mod lcu;
mod debuglog;
mod runes;
mod scout;
mod updater;
#[cfg(windows)]
mod win;

use helper::SharedState;
use serde_json::Value;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use tauri::Manager;
use tauri_plugin_clipboard_manager::ClipboardExt;

// ---------------------------------------------------------------------------
// DraftGap commands (champ select sync)
// ---------------------------------------------------------------------------

#[tauri::command]
async fn get_champ_select_session(state: tauri::State<'_, SharedState>) -> Result<Value, String> {
    state.lcu.get("lol-champ-select/v1/session").await
}

#[tauri::command]
async fn get_current_summoner(state: tauri::State<'_, SharedState>) -> Result<Value, String> {
    state.lcu.get("lol-summoner/v1/current-summoner").await
}

#[tauri::command]
async fn get_grid_champions(state: tauri::State<'_, SharedState>) -> Result<Value, String> {
    state.lcu.get("lol-champ-select/v1/all-grid-champions").await
}

#[tauri::command]
async fn get_pickable_champion_ids(state: tauri::State<'_, SharedState>) -> Result<Value, String> {
    state.lcu.get("lol-champ-select/v1/pickable-champion-ids").await
}

// ---------------------------------------------------------------------------
// Helper commands
// ---------------------------------------------------------------------------

#[tauri::command]
fn get_helper_state(state: tauri::State<'_, SharedState>) -> helper::HelperState {
    state.state()
}

#[tauri::command]
fn get_helper_config(state: tauri::State<'_, SharedState>) -> config::HelperConfig {
    state.cfg()
}

#[tauri::command]
fn set_helper_config(
    app: tauri::AppHandle,
    state: tauri::State<'_, SharedState>,
    config: config::HelperConfig,
) -> Result<Vec<String>, String> {
    config::save(&state.config_path, &config)?;
    state.tracker.lock().unwrap().settings = config.tracker.clone();
    let hotkeys_changed = state.cfg().hotkeys.slots != config.hotkeys.slots
        || state.cfg().hotkeys.enabled != config.hotkeys.enabled
        || state.cfg().hotkeys.copy_summary != config.hotkeys.copy_summary
        || state.cfg().hotkeys.toggle_overlay_edit != config.hotkeys.toggle_overlay_edit
        || state.cfg().hotkeys.toggle_overlay != config.hotkeys.toggle_overlay;
    *state.config.write().unwrap() = config;
    if hotkeys_changed {
        return Ok(hotkeys::apply(&app, &state));
    }
    Ok(vec![])
}

#[tauri::command]
fn reset_helper_config(app: tauri::AppHandle, state: tauri::State<'_, SharedState>) -> Result<config::HelperConfig, String> {
    // Keep the "first run done" flag so resetting settings doesn't replay onboarding.
    let cfg = config::HelperConfig {
        onboarded: state.cfg().onboarded,
        ..Default::default()
    };
    config::save(&state.config_path, &cfg)?;
    state.tracker.lock().unwrap().settings = cfg.tracker.clone();
    *state.config.write().unwrap() = cfg.clone();
    hotkeys::apply(&app, &state);
    Ok(cfg)
}

#[tauri::command]
fn flash_toggle(state: tauri::State<'_, SharedState>, index: usize) {
    let now = state.now();
    state.tracker.lock().unwrap().toggle(index, now);
}

#[tauri::command]
fn flash_adjust(state: tauri::State<'_, SharedState>, index: usize, delta: f64) {
    let now = state.now();
    state.tracker.lock().unwrap().adjust(index, delta, now);
}

#[tauri::command]
fn flash_reset(state: tauri::State<'_, SharedState>, index: Option<usize>) {
    let mut t = state.tracker.lock().unwrap();
    match index {
        Some(i) => t.reset(i),
        None => t.reset_all(),
    }
}

#[tauri::command]
fn set_preview(state: tauri::State<'_, SharedState>, on: bool) {
    let now = state.now();
    state.tracker.lock().unwrap().set_preview(on, now);
}

#[tauri::command]
fn copy_summary(app: tauri::AppHandle, state: tauri::State<'_, SharedState>) -> String {
    let text = state.tracker.lock().unwrap().summary_text(state.now());
    let _ = app.clipboard().write_text(text.clone());
    text
}

#[tauri::command]
fn set_overlay_edit(app: tauri::AppHandle, state: tauri::State<'_, SharedState>, on: bool) -> Result<(), String> {
    let was = state.overlay_edit.swap(on, Ordering::Relaxed);
    if was && !on {
        helper::commit_overlay_position(&app, &state)?;
    }
    Ok(())
}

#[tauri::command]
fn overlay_commit_position(app: tauri::AppHandle, state: tauri::State<'_, SharedState>) -> Result<(), String> {
    helper::commit_overlay_position(&app, &state)
}

/// Open the chat-reading debug folder in Explorer (created if missing).
#[tauri::command]
fn open_debug_folder(state: tauri::State<'_, SharedState>) -> Result<String, String> {
    let dir = helper::debug_dir(&state);
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    #[cfg(windows)]
    std::process::Command::new("explorer").arg(&dir).spawn().map_err(|e| e.to_string())?;
    Ok(dir.to_string_lossy().into_owned())
}

#[tauri::command]
fn get_scout(state: tauri::State<'_, SharedState>) -> scout::ScoutState {
    state.scout.lock().unwrap().clone()
}

#[tauri::command]
async fn get_rune_context(state: tauri::State<'_, SharedState>) -> Result<runes::RuneContext, String> {
    Ok(runes::context(&state).await)
}

#[tauri::command]
async fn get_recommended_runes(
    state: tauri::State<'_, SharedState>,
    champion_id: i64,
    position: String,
    map_id: i64,
) -> Result<Vec<helper_core::scout::RunePage>, String> {
    Ok(runes::recommended(&state, champion_id, &position, map_id).await)
}

#[tauri::command]
fn get_highelo_runes(state: tauri::State<'_, SharedState>, champion_id: i64, position: String) -> runes::HighEloResult {
    runes::highelo_pages(&state, champion_id, &position)
}

#[tauri::command]
async fn apply_rune_page(
    state: tauri::State<'_, SharedState>,
    name: String,
    page: helper_core::scout::RunePage,
) -> Result<(), String> {
    runes::apply(&state, &name, &page).await
}

#[tauri::command]
fn skip_accept(state: tauri::State<'_, SharedState>, skip: bool) {
    state.accept_skip.store(skip, Ordering::Relaxed);
}

#[tauri::command]
fn test_voice(state: tauri::State<'_, SharedState>, text: String) {
    #[cfg(windows)]
    state.speaker.say(&text, state.cfg().voice.volume);
    #[cfg(not(windows))]
    let _ = (state, text);
}

#[tauri::command]
fn get_augments(state: tauri::State<'_, SharedState>) -> helper::AugmentView {
    state.augments.lock().unwrap().clone()
}

#[tauri::command]
fn preview_augments(app: tauri::AppHandle, state: tauri::State<'_, SharedState>) {
    helper::preview_augments(&app, &state);
}

#[tauri::command]
async fn capture_preview(state: tauri::State<'_, SharedState>) -> Result<helper::PreviewImage, String> {
    let tx = state.ocr_tx.lock().unwrap().clone().ok_or("此功能僅支援 Windows")?;
    let (reply_tx, reply_rx) = std::sync::mpsc::channel();
    tx.send(helper::OcrRequest::Preview(reply_tx)).map_err(|e| e.to_string())?;
    tauri::async_runtime::spawn_blocking(move || {
        reply_rx
            .recv_timeout(std::time::Duration::from_secs(10))
            .map_err(|_| "擷取逾時".to_string())?
    })
    .await
    .map_err(|e| e.to_string())?
}

fn main() {
    crash::install();
    let lcu = Arc::new(lcu::Lcu::new());
    crash::log("lcu client ready");

    let result = tauri::Builder::default()
        .plugin(tauri_plugin_window_state::Builder::new().with_denylist(&["overlay", "augments"]).build())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_shell::init())
        .plugin(tauri_plugin_process::init())
        .plugin(tauri_plugin_clipboard_manager::init())
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(|app, shortcut, event| hotkeys::handle(app, shortcut, event))
                .build(),
        )
        .setup(move |app| {
            crash::log("setup");
            let handle = app.handle().clone();
            let shared = helper::create(&handle, lcu.clone());
            app.manage(shared.clone());
            app.manage(hotkeys::HotkeyMap::default());
            app.manage(updater::UpdateState::default());
            crash::log("state ready");
            updater::start(handle.clone());
            // The in-game windows are optional: without them the app still works.
            if let Err(e) = helper::create_overlay(&handle) {
                crash::log(&format!("overlay window failed: {e}"));
            }
            helper::start(handle, shared);
            crash::log("started");
            Ok(())
        })
        .on_window_event(|window, event| {
            // Closing the main window quits the app (including the hidden overlay).
            if window.label() == "main" {
                if let tauri::WindowEvent::CloseRequested { .. } = event {
                    window.app_handle().exit(0);
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            get_champ_select_session,
            get_current_summoner,
            get_grid_champions,
            get_pickable_champion_ids,
            get_helper_state,
            get_helper_config,
            set_helper_config,
            reset_helper_config,
            flash_toggle,
            flash_adjust,
            flash_reset,
            set_preview,
            copy_summary,
            set_overlay_edit,
            overlay_commit_position,
            test_voice,
            skip_accept,
            capture_preview,
            open_debug_folder,
            get_scout,
            get_rune_context,
            get_recommended_runes,
            get_highelo_runes,
            apply_rune_page,
            get_augments,
            preview_augments,
            updater::check_update,
            updater::get_update_info,
            updater::install_update
        ])
        .run(tauri::generate_context!());
    if let Err(e) = result {
        crash::fatal(&format!("{e}"));
    }
}
