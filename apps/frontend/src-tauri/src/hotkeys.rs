//! Global hotkeys (work while the game has focus, in any window mode).

use crate::helper::SharedState;
use std::collections::HashMap;
use std::sync::atomic::Ordering;
use std::sync::Mutex;
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_clipboard_manager::ClipboardExt;
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut, ShortcutEvent, ShortcutState};

#[derive(Clone, Copy, Debug)]
pub enum Action {
    Slot(usize),
    CopySummary,
    ToggleEdit,
    ToggleOverlay,
}

#[derive(Default)]
pub struct HotkeyMap(pub Mutex<HashMap<u32, Action>>);

/// "Ctrl+Shift+1" -> "ctrl+shift+Digit1", "Alt+F" -> "alt+KeyF".
pub fn to_accelerator(s: &str) -> String {
    s.split('+')
        .map(|t| t.trim())
        .filter(|t| !t.is_empty())
        .map(|t| {
            let lower = t.to_lowercase();
            match lower.as_str() {
                "ctrl" | "control" => "ctrl".to_string(),
                "shift" => "shift".to_string(),
                "alt" | "option" => "alt".to_string(),
                "win" | "super" | "meta" | "cmd" => "super".to_string(),
                _ if t.len() == 1 && t.chars().all(|c| c.is_ascii_digit()) => format!("Digit{t}"),
                _ if t.len() == 1 && t.chars().all(|c| c.is_ascii_alphabetic()) => {
                    format!("Key{}", t.to_uppercase())
                }
                _ if lower.starts_with("num") && t.len() == 4 => format!("Numpad{}", &t[3..]),
                _ => t.to_string(),
            }
        })
        .collect::<Vec<_>>()
        .join("+")
}

pub fn handle(app: &AppHandle, shortcut: &Shortcut, event: ShortcutEvent) {
    if event.state != ShortcutState::Pressed {
        return;
    }
    let Some(map) = app.try_state::<HotkeyMap>() else { return };
    let Some(action) = map.0.lock().unwrap().get(&shortcut.id()).copied() else { return };
    let shared = app.state::<SharedState>();
    let now = shared.now();
    match action {
        Action::Slot(i) => {
            shared.tracker.lock().unwrap().toggle(i, now);
        }
        Action::CopySummary => {
            let text = shared.tracker.lock().unwrap().summary_text(now);
            let _ = app.clipboard().write_text(text.clone());
            let _ = app.emit("helper:copied", text);
        }
        Action::ToggleEdit => {
            let v = !shared.overlay_edit.load(Ordering::Relaxed);
            shared.overlay_edit.store(v, Ordering::Relaxed);
            if !v {
                let _ = crate::helper::commit_overlay_position(app, &shared);
            }
        }
        Action::ToggleOverlay => {
            let v = !shared.overlay_hidden_by_hotkey.load(Ordering::Relaxed);
            shared.overlay_hidden_by_hotkey.store(v, Ordering::Relaxed);
        }
    }
}

/// (Re)register hotkeys from the config. Returns errors for keys that failed.
pub fn apply(app: &AppHandle, shared: &SharedState) -> Vec<String> {
    let gs = app.global_shortcut();
    let _ = gs.unregister_all();
    let cfg = shared.cfg().hotkeys;
    let mut map = HashMap::new();
    let mut errors = Vec::new();
    if cfg.enabled {
        let mut list: Vec<(String, Action)> = cfg
            .slots
            .iter()
            .enumerate()
            .map(|(i, k)| (k.clone(), Action::Slot(i)))
            .collect();
        list.push((cfg.copy_summary.clone(), Action::CopySummary));
        list.push((cfg.toggle_overlay_edit.clone(), Action::ToggleEdit));
        list.push((cfg.toggle_overlay.clone(), Action::ToggleOverlay));
        for (key, action) in list {
            if key.trim().is_empty() {
                continue;
            }
            match to_accelerator(&key).parse::<Shortcut>() {
                Ok(sc) => match gs.register(sc) {
                    Ok(()) => {
                        map.insert(sc.id(), action);
                    }
                    Err(e) => errors.push(format!("{key}: {e}")),
                },
                Err(e) => errors.push(format!("{key}: {e}")),
            }
        }
    }
    if let Some(m) = app.try_state::<HotkeyMap>() {
        *m.0.lock().unwrap() = map;
    }
    errors
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn accel() {
        assert_eq!(to_accelerator("Ctrl+Shift+1"), "ctrl+shift+Digit1");
        assert_eq!(to_accelerator("Alt + o"), "alt+KeyO");
        assert_eq!(to_accelerator("Ctrl+F5"), "ctrl+F5");
    }
}
