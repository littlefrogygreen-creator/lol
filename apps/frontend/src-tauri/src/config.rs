//! Persistent helper settings (JSON in the app config dir).

use helper_core::tracker::TrackerSettings;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// A rectangle as fractions (0..1) of the game window's client area.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
pub struct FracRect {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct OverlayConfig {
    pub enabled: bool,
    /// "left" | "top" | "right" (presets) or "custom" (dragged; uses x/y).
    pub position: String,
    /// Top-left position as a fraction of the game client area (position = "custom").
    pub x: f64,
    pub y: f64,
    pub scale: f64,
    /// "vertical" | "horizontal"
    pub layout: String,
    /// Allow clicking the overlay icons (without stealing focus from the game).
    pub clickable: bool,
    pub hide_when_unfocused: bool,
    pub opacity: f64,
    /// "list" (icon + big countdown) | "icons" (round icons only)
    pub style: String,
    /// Only show enemies whose Flash is on cooldown.
    pub only_cooldown: bool,
    /// Inhibitor respawn / Baron / Elder timers under the Flash list.
    pub objectives: bool,
}

impl Default for OverlayConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            position: "left".into(),
            x: 0.005,
            y: 0.20,
            scale: 1.0,
            layout: "vertical".into(),
            // Click-through by default so it never eats clicks meant for the game.
            clickable: false,
            hide_when_unfocused: true,
            opacity: 0.95,
            style: "list".into(),
            only_cooldown: false,
            objectives: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct VoiceConfig {
    pub enabled: bool,
    pub warn: bool,
    pub announce_detect: bool,
    pub announce_accept: bool,
    pub volume: f64,
}

impl Default for VoiceConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            warn: true,
            announce_detect: false,
            announce_accept: false,
            volume: 0.8,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct HotkeyConfig {
    pub enabled: bool,
    /// One per enemy slot in role order (top, jungle, mid, bot, support).
    pub slots: Vec<String>,
    pub copy_summary: String,
    pub toggle_overlay_edit: String,
    pub toggle_overlay: String,
}

impl Default for HotkeyConfig {
    fn default() -> Self {
        Self {
            enabled: false, // most players mark Flash via the Tab scoreboard instead
            slots: (1..=5).map(|i| format!("Ctrl+Shift+{i}")).collect(),
            copy_summary: "Ctrl+Shift+0".into(),
            toggle_overlay_edit: "Ctrl+Shift+O".into(),
            toggle_overlay: "Ctrl+Shift+H".into(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct HelperConfig {
    pub auto_accept: bool,
    /// Seconds to wait before accepting (gives time to decline manually).
    pub auto_accept_delay: f64,
    pub chat_ocr: bool,
    /// None = automatic (bottom-left chat area derived from window size).
    pub ocr_region: Option<FracRect>,
    /// "auto" or an OCR language tag such as "zh-Hant-TW".
    pub ocr_language: String,
    pub ocr_interval_ms: u64,
    /// Look up the enemy players (rank, recent games) when a game starts.
    pub scout_enemies: bool,
    /// Collect high-elo players' rune pages in the background (for rune suggestions).
    pub collect_highelo: bool,
    /// Capture the game window itself (not blocked by other windows) when possible.
    pub capture_window: bool,
    /// Write a chat-reading log and images of flash messages to the debug folder.
    pub ocr_debug: bool,
    pub tracker: TrackerSettings,
    pub overlay: OverlayConfig,
    pub voice: VoiceConfig,
    pub hotkeys: HotkeyConfig,
    /// Switch tabs automatically (champ select -> draft, in game -> flash).
    pub auto_switch_tab: bool,
    /// Bring the window to front when champ select starts.
    pub focus_on_champ_select: bool,
    /// ARAM Mayhem: read the augment cards on screen and show their tier above them.
    pub aram_augments: bool,
    /// First-run guide completed.
    pub onboarded: bool,
}

impl Default for HelperConfig {
    fn default() -> Self {
        Self {
            auto_accept: true,
            auto_accept_delay: 1.0,
            chat_ocr: true,
            ocr_region: None,
            ocr_language: "auto".into(),
            ocr_interval_ms: 350,
            scout_enemies: true,
            collect_highelo: true,
            capture_window: true,
            ocr_debug: true,
            tracker: TrackerSettings::default(),
            overlay: OverlayConfig::default(),
            voice: VoiceConfig::default(),
            hotkeys: HotkeyConfig::default(),
            auto_switch_tab: true,
            focus_on_champ_select: false,
            aram_augments: true,
            onboarded: false,
        }
    }
}

/// Automatic chat region: LoL's HUD scales with the window *height*, so the chat box
/// is sized relative to the height (this also works for ultrawide resolutions).
pub fn auto_chat_rect(client_w: i32, client_h: i32) -> (i32, i32, i32, i32) {
    let h = client_h as f64;
    let w = client_w as f64;
    let x = (0.006 * h).round();
    let y = (0.50 * h).round();
    let rw = (0.58 * h).min(w * 0.55).round();
    let rh = (0.345 * h).round();
    (x as i32, y as i32, rw as i32, rh as i32)
}

pub fn chat_rect(cfg: &HelperConfig, client_w: i32, client_h: i32) -> (i32, i32, i32, i32) {
    match cfg.ocr_region {
        Some(r) => {
            let w = client_w as f64;
            let h = client_h as f64;
            let x = (r.x.clamp(0.0, 1.0) * w).round() as i32;
            let y = (r.y.clamp(0.0, 1.0) * h).round() as i32;
            let rw = (r.w.clamp(0.01, 1.0) * w).round() as i32;
            let rh = (r.h.clamp(0.01, 1.0) * h).round() as i32;
            (x, y, rw.min(client_w - x).max(8), rh.min(client_h - y).max(8))
        }
        None => auto_chat_rect(client_w, client_h),
    }
}

pub fn load(path: &PathBuf) -> HelperConfig {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

pub fn save(path: &PathBuf, cfg: &HelperConfig) -> Result<(), String> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    let s = serde_json::to_string_pretty(cfg).map_err(|e| e.to_string())?;
    std::fs::write(path, s).map_err(|e| e.to_string())
}
