//! The in-game helper: auto accept, live game tracking, chat OCR, overlay, hotkeys.

use crate::config::{self, HelperConfig};
use crate::lcu::Lcu;
use helper_core::chat::{parse_line, ping_key, ChatDedupe, FlashPing};
use helper_core::live::{parse_all_game_data, parse_champion_summary, parse_gameflow_session, ChampionTable};
use helper_core::tracker::{AlertKind, GameChange, Snapshot, Tracker};
use serde::Serialize;
use std::path::PathBuf;
use helper_core::augments::AugmentHit;
use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, RwLock};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager};

#[derive(Debug, Clone, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    pub lcu_connected: bool,
    pub lcu_error: Option<String>,
    pub phase: String,
    pub accept_count: u32,
    pub accept_pending_secs: Option<f64>,
    pub game_window: bool,
    pub game_window_size: Option<(i32, i32)>,
    pub capture_method: String,
    pub capture_error: Option<String>,
    pub ocr_language: String,
    pub ocr_languages: Vec<String>,
    pub ocr_error: Option<String>,
    pub ocr_active: bool,
    pub ocr_ms: u64,
    pub ocr_count: u64,
    pub last_ocr_lines: Vec<String>,
    pub last_detection: Option<String>,
    pub overlay_edit: bool,
    pub overlay_visible: bool,
    /// "fullscreen" | "windowed" | "borderless" | "" (unknown)
    pub window_mode: String,
    pub accept_skipped: bool,
    /// Share (0..1) of the chat area hidden behind our own windows on the last pass.
    pub chat_covered: f64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HelperState {
    pub snapshot: Snapshot,
    pub status: Status,
    pub overlay: config::OverlayConfig,
}

pub enum OcrRequest {
    Preview(std::sync::mpsc::Sender<Result<PreviewImage, String>>),
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct PreviewImage {
    pub png_base64: String,
    pub width: usize,
    pub height: usize,
    /// The chat area exactly as the OCR receives it (after clean-up), if OCR is available.
    pub ocr_png_base64: Option<String>,
    /// Whether this is the game window (false = whole primary screen).
    pub is_game: bool,
    /// Current chat region in fractions of the image.
    pub region: config::FracRect,
    pub auto_region: config::FracRect,
    pub lines: Vec<String>,
}

/// Augment cards currently on screen. Coordinates are fractions of the game window.
#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AugmentView {
    pub hits: Vec<AugmentHit>,
    pub preview: bool,
    #[serde(skip)]
    pub preview_until: f64,
}

pub struct Shared {
    pub augments: Mutex<AugmentView>,
    /// The full-screen augment badge window: left out of our own-window masking.
    pub augment_hwnd: AtomicIsize,
    pub config: RwLock<HelperConfig>,
    pub config_path: PathBuf,
    pub tracker: Mutex<Tracker>,
    pub status: Mutex<Status>,
    pub lcu: Arc<Lcu>,
    pub start: Instant,
    pub game_generation: AtomicU64,
    pub overlay_edit: AtomicBool,
    pub overlay_hidden_by_hotkey: AtomicBool,
    pub accept_skip: AtomicBool,
    pub ocr_tx: Mutex<Option<std::sync::mpsc::Sender<OcrRequest>>>,
    pub scout: Mutex<crate::scout::ScoutState>,
    pub highelo: Mutex<crate::runes::HighEloState>,
    #[cfg(windows)]
    pub speaker: crate::win::tts::Speaker,
}

impl Shared {
    pub fn now(&self) -> f64 {
        self.start.elapsed().as_secs_f64()
    }

    pub fn cfg(&self) -> HelperConfig {
        self.config.read().unwrap().clone()
    }

    pub fn say(&self, text: &str) {
        let cfg = self.cfg();
        if !cfg.voice.enabled {
            return;
        }
        #[cfg(windows)]
        self.speaker.say(text, cfg.voice.volume);
        #[cfg(not(windows))]
        let _ = text;
    }

    pub fn state(&self) -> HelperState {
        let now = self.now();
        let snapshot = self.tracker.lock().unwrap().snapshot(now);
        let mut status = self.status.lock().unwrap().clone();
        status.overlay_edit = self.overlay_edit.load(Ordering::Relaxed);
        status.accept_skipped = self.accept_skip.load(Ordering::Relaxed);
        HelperState {
            snapshot,
            status,
            overlay: self.cfg().overlay,
        }
    }
}

pub type SharedState = Arc<Shared>;

pub fn create(app: &AppHandle, lcu: Arc<Lcu>) -> SharedState {
    let config_path = app
        .path()
        .app_config_dir()
        .unwrap_or_else(|_| std::env::temp_dir())
        .join("lol-helper.json");
    let cfg = config::load(&config_path);
    let tracker = Tracker::new(cfg.tracker.clone());
    Arc::new(Shared {
        augments: Mutex::new(AugmentView::default()),
        augment_hwnd: AtomicIsize::new(0),
        config: RwLock::new(cfg),
        config_path,
        tracker: Mutex::new(tracker),
        status: Mutex::new(Status::default()),
        lcu,
        start: Instant::now(),
        game_generation: AtomicU64::new(0),
        overlay_edit: AtomicBool::new(false),
        overlay_hidden_by_hotkey: AtomicBool::new(false),
        accept_skip: AtomicBool::new(false),
        ocr_tx: Mutex::new(None),
        scout: Mutex::new(Default::default()),
        highelo: Mutex::new(Default::default()),
        #[cfg(windows)]
        speaker: crate::win::tts::Speaker::new(),
    })
}

// ---------------------------------------------------------------------------
// Background loops
// ---------------------------------------------------------------------------

pub fn start(app: AppHandle, shared: SharedState) {
    tauri::async_runtime::spawn(lcu_loop(app.clone(), shared.clone()));
    tauri::async_runtime::spawn(live_loop(app.clone(), shared.clone()));
    tauri::async_runtime::spawn(tick_loop(app.clone(), shared.clone()));
    tauri::async_runtime::spawn(crate::runes::crawler_loop(shared.clone()));
    #[cfg(windows)]
    {
        start_ocr_thread(app.clone(), shared.clone());
        start_overlay_thread(app.clone(), shared.clone());
    }
    crate::hotkeys::apply(&app, &shared);
}

const GAME_PHASES: &[&str] = &["GameStart", "InProgress", "Reconnect"];

/// Read both teams from the client while the loading screen is up.
async fn try_pregame(app: &AppHandle, shared: &SharedState, champs: &mut ChampionTable, puuid: &mut String) {
    if champs.is_empty() {
        if let Ok(v) = shared.lcu.get("lol-game-data/assets/v1/champion-summary.json").await {
            *champs = parse_champion_summary(&v);
        }
    }
    if puuid.is_empty() {
        if let Ok(v) = shared.lcu.get("lol-summoner/v1/current-summoner").await {
            *puuid = v.get("puuid").and_then(|x| x.as_str()).unwrap_or_default().to_string();
        }
    }
    let Ok(session) = shared.lcu.get("lol-gameflow/v1/session").await else { return };
    if let Some(g) = parse_gameflow_session(&session, puuid, champs) {
        let change = shared.tracker.lock().unwrap().set_pregame(g, shared.now());
        if change == GameChange::Started {
            shared.game_generation.fetch_add(1, Ordering::Relaxed);
            let _ = app.emit("helper:game", "loading");
        }
    }
}

async fn lcu_loop(app: AppHandle, shared: SharedState) {
    let mut last_phase = String::new();
    let mut ready_seen_at: Option<Instant> = None;
    let mut champs = ChampionTable::new();
    let mut puuid = String::new();
    let mut scouted_gen = u64::MAX;
    loop {
        let phase = match shared.lcu.get("lol-gameflow/v1/gameflow-phase").await {
            Ok(v) => {
                let mut st = shared.status.lock().unwrap();
                st.lcu_connected = true;
                st.lcu_error = None;
                v.as_str().unwrap_or("None").to_string()
            }
            Err(e) => {
                let mut st = shared.status.lock().unwrap();
                st.lcu_connected = false;
                st.lcu_error = Some(e);
                String::new()
            }
        };
        if phase != last_phase {
            shared.status.lock().unwrap().phase = phase.clone();
            let _ = app.emit("helper:phase", phase.clone());
            if phase == "ChampSelect" && shared.cfg().focus_on_champ_select {
                if let Some(w) = app.get_webview_window("main") {
                    let _ = w.unminimize();
                    let _ = w.set_focus();
                }
            }
            if phase != "ReadyCheck" {
                shared.accept_skip.store(false, Ordering::Relaxed);
            }
            if phase.is_empty() {
                puuid.clear();
            }
            last_phase = phase.clone();
        }

        // Loading screen: enemies are known before the Live Client API answers.
        let (in_game, loading) = {
            let t = shared.tracker.lock().unwrap();
            (t.is_in_game(), t.is_loading())
        };
        if GAME_PHASES.contains(&phase.as_str()) {
            if !in_game {
                try_pregame(&app, &shared, &mut champs, &mut puuid).await;
            }
            // Look up the enemies once per game.
            let gen = shared.game_generation.load(Ordering::Relaxed);
            let has_game = shared.tracker.lock().unwrap().is_in_game();
            if has_game && gen != scouted_gen && shared.cfg().scout_enemies {
                scouted_gen = gen;
                if champs.is_empty() {
                    if let Ok(v) = shared.lcu.get("lol-game-data/assets/v1/champion-summary.json").await {
                        champs = parse_champion_summary(&v);
                    }
                }
                tauri::async_runtime::spawn(crate::scout::run(
                    app.clone(),
                    shared.clone(),
                    gen,
                    puuid.clone(),
                    champs.clone(),
                ));
            }
        } else if loading && !phase.is_empty() {
            let now = shared.now();
            if shared.tracker.lock().unwrap().end_pregame(now) == GameChange::Ended {
                shared.game_generation.fetch_add(1, Ordering::Relaxed);
                let _ = app.emit("helper:game", "ended");
            }
        }

        // Auto accept
        if phase == "ReadyCheck" {
            let cfg = shared.cfg();
            if cfg.auto_accept && !shared.accept_skip.load(Ordering::Relaxed) {
                let check = shared.lcu.get("lol-matchmaking/v1/ready-check").await.unwrap_or_default();
                let in_progress = check.get("state").and_then(|s| s.as_str()) == Some("InProgress");
                let response = check
                    .get("playerResponse")
                    .and_then(|s| s.as_str())
                    .unwrap_or("None")
                    .to_string();
                if in_progress && response == "None" {
                    let seen = *ready_seen_at.get_or_insert_with(Instant::now);
                    let waited = seen.elapsed().as_secs_f64();
                    let left = cfg.auto_accept_delay - waited;
                    shared.status.lock().unwrap().accept_pending_secs = Some(left.max(0.0));
                    if left <= 0.0 {
                        if shared.lcu.post("lol-matchmaking/v1/ready-check/accept").await.is_ok() {
                            let n = {
                                let mut st = shared.status.lock().unwrap();
                                st.accept_count += 1;
                                st.accept_pending_secs = None;
                                st.accept_count
                            };
                            let _ = app.emit("helper:accepted", n);
                            if cfg.voice.announce_accept {
                                shared.say("已自動接受對戰");
                            }
                        }
                    }
                } else {
                    shared.status.lock().unwrap().accept_pending_secs = None;
                }
            }
        } else {
            ready_seen_at = None;
            shared.status.lock().unwrap().accept_pending_secs = None;
        }

        let delay = if phase == "ReadyCheck" { 250 } else if phase.is_empty() { 3000 } else { 1000 };
        tokio::time::sleep(Duration::from_millis(delay)).await;
    }
}

async fn live_loop(app: AppHandle, shared: SharedState) {
    let client = shared.lcu.http().clone();
    let mut failures = 0u32;
    loop {
        let res = client
            .get("https://127.0.0.1:2999/liveclientdata/allgamedata")
            .timeout(Duration::from_millis(1500))
            .send()
            .await;
        let info = match res {
            Ok(r) if r.status().is_success() => r.json::<serde_json::Value>().await.ok().and_then(|v| parse_all_game_data(&v)),
            _ => None,
        };
        let got = info.is_some();
        if got {
            failures = 0;
        } else {
            failures += 1;
        }
        // Tolerate a few failed polls (loading spikes) before ending a match.
        if got || failures >= 5 {
            let now = shared.now();
            let change = shared.tracker.lock().unwrap().update_game(info, now);
            match change {
                GameChange::Started => {
                    shared.game_generation.fetch_add(1, Ordering::Relaxed);
                    let _ = app.emit("helper:game", "started");
                }
                GameChange::Ended => {
                    shared.game_generation.fetch_add(1, Ordering::Relaxed);
                    let _ = app.emit("helper:game", "ended");
                }
                GameChange::None => {}
            }
        }
        let in_game = shared.tracker.lock().unwrap().is_in_game();
        tokio::time::sleep(Duration::from_millis(if in_game { 1000 } else { 2500 })).await;
    }
}

async fn tick_loop(app: AppHandle, shared: SharedState) {
    loop {
        let now = shared.now();
        let alerts = shared.tracker.lock().unwrap().tick(now);
        let cfg = shared.cfg();
        for a in alerts {
            match a.kind {
                AlertKind::Warn if cfg.voice.warn => {
                    shared.say(&format!("{} 閃現 {} 秒後回來", a.champion_name, a.seconds_left.round()))
                }
                AlertKind::Ready => shared.say(&format!("{} 閃現好了", a.champion_name)),
                _ => {}
            }
            let _ = app.emit("helper:alert", &a);
        }
        tokio::time::sleep(Duration::from_millis(250)).await;
    }
}

/// What happened to one OCR'd line (for the debug log).
pub struct LineReport {
    pub raw: String,
    /// "enemy name: kind" if the line was understood as a flash ping.
    pub parsed: Option<String>,
    /// Seconds between the message first appearing and now, if it was new.
    pub fresh_ago: Option<f64>,
    /// "計時開始" / "沒採用" when a new ping reached the timer.
    pub outcome: Option<&'static str>,
}

/// Apply pings found in OCR lines. Shared by the OCR thread and tests.
/// `captured_at`: `shared.now()` when the screenshot was taken (OCR itself takes a while).
pub fn handle_ocr_lines(
    shared: &Shared,
    lines: &[String],
    dedupe: &mut ChatDedupe,
    captured_at: f64,
) -> (Vec<FlashPing>, Vec<LineReport>) {
    let now = shared.now();
    let mut tracker = shared.tracker.lock().unwrap();
    let candidates = tracker.candidates();
    let parsed: Vec<Option<FlashPing>> = lines.iter().map(|l| parse_line(l, &candidates)).collect();
    let keyed: Vec<(String, String)> = lines.iter().zip(&parsed).map(|(l, p)| (l.clone(), ping_key(p))).collect();
    let fresh = dedupe.new_lines(&keyed, captured_at);
    let mut report: Vec<LineReport> = lines
        .iter()
        .zip(&parsed)
        .map(|(l, p)| LineReport {
            raw: l.clone(),
            parsed: p.as_ref().map(|p| {
                let name = candidates
                    .iter()
                    .find(|c| c.is_enemy && c.index == p.enemy_index)
                    .and_then(|c| c.names.first().cloned())
                    .unwrap_or_default();
                format!("{name} {:?} ({:.0}%)", p.kind, p.confidence * 100.0)
            }),
            fresh_ago: None,
            outcome: None,
        })
        .collect();
    let mut applied = Vec::new();
    for f in fresh {
        let ago = (now - f.first_seen).max(0.0);
        report[f.index].fresh_ago = Some(ago);
        if let Some(p) = &parsed[f.index] {
            if tracker.apply_ping(p, now, ago) {
                applied.push(p.clone());
                report[f.index].outcome = Some("計時開始");
            } else {
                report[f.index].outcome = Some("沒採用（重複或過期）");
            }
        }
    }
    (applied, report)
}

#[cfg(windows)]
fn start_ocr_thread(app: AppHandle, shared: SharedState) {
    use crate::win::capture::{Capturer, Rect};
    use crate::win::ocr::{self, Ocr};
    use crate::win::window::find_game_window;
    use helper_core::image::{fingerprint, fingerprint_diff, preprocess_for_ocr};

    let (tx, rx) = std::sync::mpsc::channel::<OcrRequest>();
    *shared.ocr_tx.lock().unwrap() = Some(tx);

    std::thread::spawn(move || {
        ocr::init_thread();
        let mut capturer = Capturer::new();
        let mut engine: Option<Ocr> = None;
        let mut engine_lang = String::new();
        let mut dedupe = ChatDedupe::default();
        let mut debug = crate::debuglog::DebugLog::new(debug_dir(&shared));
        let mut logged_enemies: Vec<String> = Vec::new();
        let mut generation = u64::MAX;
        let mut last_fp: Vec<u8> = Vec::new();
        let mut last_ocr = Instant::now() - Duration::from_secs(60);
        let mut last_mode_check = Instant::now() - Duration::from_secs(60);
        let mut window_mode: &'static str = "";
        let mut last_aug = Instant::now() - Duration::from_secs(60);
        let mut aug_misses = 0u32;
        shared.status.lock().unwrap().ocr_languages = ocr::available_languages();

        loop {
            let cfg = shared.cfg();
            // (Re)create the OCR engine when the language setting changes.
            if engine.is_none() || engine_lang != cfg.ocr_language {
                engine_lang = cfg.ocr_language.clone();
                match Ocr::new(&cfg.ocr_language) {
                    Ok(e) => {
                        let mut st = shared.status.lock().unwrap();
                        st.ocr_language = e.language.clone();
                        st.ocr_error = None;
                        engine = Some(e);
                    }
                    Err(e) => {
                        shared.status.lock().unwrap().ocr_error = Some(e);
                        engine = None;
                    }
                }
            }

            let game = find_game_window();
            if game.is_some() && last_mode_check.elapsed() > Duration::from_secs(5) {
                last_mode_check = Instant::now();
                window_mode = match crate::win::process::game_window_mode() {
                    Some(0) => "fullscreen",
                    Some(1) => "windowed",
                    Some(2) => "borderless",
                    _ => "",
                };
            }
            {
                let mut st = shared.status.lock().unwrap();
                st.game_window = game.is_some();
                st.game_window_size = game.map(|g| (g.w, g.h));
                st.window_mode = window_mode.to_string();
            }

            // Requests from the UI (region picker preview).
            while let Ok(req) = rx.try_recv() {
                match req {
                    OcrRequest::Preview(reply) => {
                        let result = build_preview(
                            &shared,
                            &cfg,
                            &mut capturer,
                            engine.as_ref(),
                            game,
                            cfg.capture_window && window_mode != "fullscreen",
                        );
                        let _ = reply.send(result);
                    }
                }
            }

            let gen = shared.game_generation.load(Ordering::Relaxed);
            if gen != generation {
                generation = gen;
                dedupe.reset();
                last_fp.clear();
            }

            // ARAM Mayhem augment cards (independent of chat reading).
            let aug_on = cfg.aram_augments && engine.is_some() && {
                let t = shared.tracker.lock().unwrap();
                t.is_live() && helper_core::augments::mode_has_augments(t.game_mode())
            };
            if aug_on {
                if last_aug.elapsed() > Duration::from_millis(900) {
                    last_aug = Instant::now();
                    let found = game.filter(|g| !g.minimized && g.w > 100 && g.h > 100).and_then(|g| {
                        scan_augments(
                            &mut capturer,
                            engine.as_ref().unwrap(),
                            g,
                            cfg.capture_window && window_mode != "fullscreen",
                            shared.augment_hwnd.load(Ordering::Relaxed),
                        )
                    });
                    set_augments(&app, &shared, found.unwrap_or_default(), &mut aug_misses);
                }
            } else if !shared.augments.lock().unwrap().preview {
                set_augments(&app, &shared, Vec::new(), &mut aug_misses);
            }

            let live = shared.tracker.lock().unwrap().is_live();
            let active = cfg.chat_ocr && live && engine.is_some();
            shared.status.lock().unwrap().ocr_active = active;
            if !active {
                std::thread::sleep(Duration::from_millis(500));
                continue;
            }
            if cfg.ocr_debug {
                let names: Vec<String> = shared
                    .tracker
                    .lock()
                    .unwrap()
                    .snapshot(shared.now())
                    .enemies
                    .iter()
                    .map(|e| e.champion_name.clone())
                    .collect();
                if !names.is_empty() && names != logged_enemies {
                    debug.game_started(&names);
                    logged_enemies = names;
                }
            }
            let Some(g) = game.filter(|g| !g.minimized && g.w > 100 && g.h > 100) else {
                std::thread::sleep(Duration::from_millis(500));
                continue;
            };
            let (rx_, ry, rw, rh) = config::chat_rect(&cfg, g.w, g.h);
            let rect = Rect { x: g.x + rx_, y: g.y + ry, w: rw, h: rh };
            let captured_at = shared.now();
            let allow_window = cfg.capture_window && window_mode != "fullscreen";
            let mut img = capturer.grab_game(g.hwnd, rect, allow_window);
            // A screen capture also contains whatever is on top of the game: cut out our
            // own windows at least.
            let covered = match img.as_mut() {
                Some((img, false)) => mask_own_windows(img, rect.x, rect.y, g.hwnd, shared.augment_hwnd.load(Ordering::Relaxed)),
                _ => 0.0,
            };
            let img = img.map(|(img, _)| img);
            {
                let mut st = shared.status.lock().unwrap();
                st.capture_method = capturer.method.to_string();
                st.capture_error = capturer.last_error();
                st.chat_covered = covered;
            }
            if let Some(img) = img {
                let fp = fingerprint(&img);
                let changed = fingerprint_diff(&fp, &last_fp) > 1.5;
                if changed || last_ocr.elapsed() > Duration::from_secs(3) {
                    last_fp = fp;
                    last_ocr = Instant::now();
                    let engine = engine.as_ref().unwrap();
                    let pre = preprocess_for_ocr(&img, ocr_scale(&img, engine.max_dim));
                    let t0 = Instant::now();
                    match engine.recognize(&pre) {
                        Ok(lines) => {
                            let texts: Vec<String> = lines.into_iter().map(|l| l.text).collect();
                            let (applied, report) =
                                handle_ocr_lines(&shared, &texts, &mut dedupe, captured_at);
                            if cfg.ocr_debug {
                                let gt = shared.tracker.lock().unwrap().snapshot(shared.now()).game_time;
                                debug.record(&crate::debuglog::Pass {
                                    game_time: gt,
                                    capture: capturer.method,
                                    ocr_ms: t0.elapsed().as_millis() as u64,
                                    delay_ms: ((shared.now() - captured_at) * 1000.0) as u64,
                                    region: (rect.w, rect.h),
                                    lines: &report,
                                    crop: &img,
                                    ocr_input: &pre,
                                });
                            }
                            let mut st = shared.status.lock().unwrap();
                            st.ocr_ms = t0.elapsed().as_millis() as u64;
                            st.ocr_count += 1;
                            st.ocr_error = None;
                            st.last_ocr_lines = texts;
                            drop(st);
                            for p in applied {
                                let name = shared
                                    .tracker
                                    .lock()
                                    .unwrap()
                                    .snapshot(shared.now())
                                    .enemies
                                    .get(p.enemy_index)
                                    .map(|e| e.champion_name.clone())
                                    .unwrap_or_default();
                                shared.status.lock().unwrap().last_detection =
                                    Some(format!("{name} ← {}", p.raw));
                                let _ = app.emit("helper:detected", &p);
                                if cfg.voice.announce_detect {
                                    shared.say(&format!("{name} 沒有閃現"));
                                }
                            }
                        }
                        Err(e) => shared.status.lock().unwrap().ocr_error = Some(e),
                    }
                }
            }
            std::thread::sleep(Duration::from_millis(cfg.ocr_interval_ms.clamp(150, 2000)));
        }
    });
}

/// Where the augment cards appear, as fractions of the game window (x, y, w, h).
#[cfg(windows)]
const AUGMENT_REGION: (f64, f64, f64, f64) = (0.06, 0.10, 0.82, 0.66);

/// Reads the centre of the game window and returns the augment cards found there,
/// in fractions of the game window.
#[cfg(windows)]
fn scan_augments(
    capturer: &mut crate::win::capture::Capturer,
    engine: &crate::win::ocr::Ocr,
    g: crate::win::window::GameWindow,
    allow_window: bool,
    skip_hwnd: isize,
) -> Option<Vec<AugmentHit>> {
    use crate::win::capture::Rect;
    use helper_core::augments::{match_cards, TextBox};
    use helper_core::image::preprocess_for_ocr;
    let (fx, fy, fw, fh) = AUGMENT_REGION;
    let rect = Rect {
        x: g.x + (fx * g.w as f64) as i32,
        y: g.y + (fy * g.h as f64) as i32,
        w: (fw * g.w as f64) as i32,
        h: (fh * g.h as f64) as i32,
    };
    let (mut img, from_window) = capturer.grab_game(g.hwnd, rect, allow_window)?;
    if !from_window {
        mask_own_windows(&mut img, rect.x, rect.y, g.hwnd, skip_hwnd);
    }
    let img = img.downscale(engine.max_dim as usize);
    // Small windows: enlarge a little so the titles stay readable.
    let scale = if img.height < 560 { 1.5 } else { 1.0 };
    let pre = preprocess_for_ocr(&img, scale);
    let lines = engine.recognize(&pre).ok()?;
    let boxes: Vec<TextBox> = lines
        .into_iter()
        .map(|l| TextBox { text: l.text, x: l.x, y: l.y, w: l.w, h: l.h })
        .collect();
    let hits = match_cards(&boxes, pre.width as f64, pre.height as f64)
        .into_iter()
        .map(|mut h| {
            h.x = fx + h.x * fw;
            h.w *= fw;
            h.y = fy + h.y * fh;
            h.h *= fh;
            h
        })
        .collect();
    Some(hits)
}

/// Updates the cards on screen; they disappear after two passes without any.
fn set_augments(app: &AppHandle, shared: &Shared, hits: Vec<AugmentHit>, misses: &mut u32) {
    let mut view = shared.augments.lock().unwrap();
    if hits.is_empty() {
        *misses += 1;
        if view.hits.is_empty() || (*misses < 2 && !view.preview) {
            return;
        }
        *view = AugmentView::default();
    } else {
        *misses = 0;
        let same = view.hits.len() == hits.len()
            && view.hits.iter().zip(&hits).all(|(a, b)| a.id == b.id && (a.x - b.x).abs() < 0.01 && (a.y - b.y).abs() < 0.01);
        if same && !view.preview {
            return;
        }
        *view = AugmentView { hits, preview: false, preview_until: 0.0 };
    }
    let _ = app.emit("helper:augments", &*view);
}

/// Sample cards on screen for a few seconds, so the user can see what it looks like.
pub fn preview_augments(app: &AppHandle, shared: &Shared) {
    // Title positions measured from a 16:9 screenshot of the pick screen.
    let picks = [(3081, 0.152), (1005, 0.425), (2043, 0.698)];
    let hits = picks
        .iter()
        .filter_map(|(id, x)| {
            let a = helper_core::augments::by_id(*id)?;
            Some(AugmentHit {
                id: *id,
                name: a.zh.clone(),
                tier: a.tier.clone(),
                rarity: a.rarity.clone(),
                x: *x,
                y: 0.447,
                w: 0.15,
                h: 0.033,
                score: 1.0,
            })
        })
        .collect();
    let view = AugmentView { hits, preview: true, preview_until: shared.now() + 8.0 };
    let _ = app.emit("helper:augments", &view);
    *shared.augments.lock().unwrap() = view;
}

/// Upscale small chat text: 3x reads the tiny red enemy names noticeably better than 2x.
#[cfg(windows)]
fn ocr_scale(img: &helper_core::image::Bgra, max_dim: u32) -> f64 {
    let longest = img.width.max(img.height).max(1) as f64;
    (max_dim as f64 / longest).min(3.0)
}

/// Black out our own windows that sit above the game inside `img` (captured at screen
/// position `ox, oy`), so the OCR never reads the helper's own text. Returns the share of
/// the image that was covered.
#[cfg(windows)]
fn mask_own_windows(img: &mut helper_core::image::Bgra, ox: i32, oy: i32, game_hwnd: isize, skip: isize) -> f64 {
    let total = (img.width * img.height).max(1) as f64;
    let mut painted = 0usize;
    for (hwnd, (x, y, w, h)) in crate::win::window::own_windows_above(game_hwnd) {
        // The badge window is mostly transparent and kept out of captures.
        if hwnd == skip {
            continue;
        }
        painted += img.blank((x - ox) as i64, (y - oy) as i64, w as i64, h as i64);
    }
    (painted as f64 / total).min(1.0)
}

/// Screen-capture fallback for the preview. The user just clicked in our window, so it is
/// probably on top of the game: ask Windows to leave our windows out of this capture so
/// the chat underneath shows; where that is not supported, black them out instead.
#[cfg(windows)]
fn screen_preview(
    capturer: &mut crate::win::capture::Capturer,
    rect: crate::win::capture::Rect,
    game_hwnd: isize,
) -> Result<helper_core::image::Bgra, String> {
    use crate::win::window::{exclude_from_capture, own_windows_above};
    let ours = own_windows_above(game_hwnd);
    let mut excluded = true;
    for (h, _) in &ours {
        excluded &= exclude_from_capture(*h, true);
    }
    if !ours.is_empty() {
        std::thread::sleep(Duration::from_millis(250));
    }
    let mut img = None;
    for _ in 0..5 {
        img = capturer.grab(rect);
        if img.is_some() {
            break;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    for (h, _) in &ours {
        exclude_from_capture(*h, false);
    }
    let mut img = img.ok_or("擷取畫面失敗")?;
    if !excluded {
        mask_own_windows(&mut img, rect.x, rect.y, game_hwnd, 0);
    }
    Ok(img)
}

#[cfg(windows)]
fn build_preview(
    shared: &Shared,
    cfg: &HelperConfig,
    capturer: &mut crate::win::capture::Capturer,
    engine: Option<&crate::win::ocr::Ocr>,
    game: Option<crate::win::window::GameWindow>,
    allow_window: bool,
) -> Result<PreviewImage, String> {
    use crate::win::capture::Rect;
    use helper_core::image::preprocess_for_ocr;
    let _ = shared;
    let (rect, is_game, g) = match game.filter(|g| !g.minimized) {
        Some(g) => (Rect { x: g.x, y: g.y, w: g.w, h: g.h }, true, g),
        None => return Err("找不到遊戲視窗。請在遊戲中（例如訓練模式）開啟此功能。".into()),
    };
    let mut img = None;
    if allow_window {
        for _ in 0..3 {
            if let Some((i, true)) = capturer.grab_game(g.hwnd, rect, true) {
                img = Some(i);
                break;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
    }
    let img = match img {
        Some(i) => i,
        None => screen_preview(capturer, rect, g.hwnd)?,
    };
    let (cx, cy, cw, ch) = config::chat_rect(cfg, rect.w, rect.h);
    let (ax, ay, aw, ah) = config::auto_chat_rect(rect.w, rect.h);
    let frac = |x: i32, y: i32, w: i32, h: i32| config::FracRect {
        x: x as f64 / rect.w as f64,
        y: y as f64 / rect.h as f64,
        w: w as f64 / rect.w as f64,
        h: h as f64 / rect.h as f64,
    };
    let (lines, ocr_png_base64) = match engine {
        Some(e) => {
            let crop = img.crop(cx as usize, cy as usize, cw as usize, ch as usize);
            let pre = preprocess_for_ocr(&crop, ocr_scale(&crop, e.max_dim));
            let lines = e.recognize(&pre).map(|l| l.into_iter().map(|l| l.text).collect()).unwrap_or_default();
            (lines, encode_png(&pre.downscale(900)).ok())
        }
        None => (vec![], None),
    };
    let small = img.downscale(1280);
    Ok(PreviewImage {
        png_base64: encode_png(&small)?,
        width: small.width,
        height: small.height,
        ocr_png_base64,
        is_game,
        region: frac(cx, cy, cw, ch),
        auto_region: frac(ax, ay, aw, ah),
        lines,
    })
}

#[allow(dead_code)]
pub fn debug_dir(shared: &Shared) -> PathBuf {
    shared.config_path.parent().map(|p| p.join("debug")).unwrap_or_else(|| PathBuf::from("debug"))
}

fn encode_png(img: &helper_core::image::Bgra) -> Result<String, String> {
    use base64::Engine;
    Ok(base64::engine::general_purpose::STANDARD.encode(png_bytes(img)?))
}

pub fn png_bytes(img: &helper_core::image::Bgra) -> Result<Vec<u8>, String> {
    let mut buf = Vec::new();
    {
        let mut enc = png::Encoder::new(&mut buf, img.width as u32, img.height as u32);
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        let mut w = enc.write_header().map_err(|e| e.to_string())?;
        w.write_image_data(&img.to_rgba()).map_err(|e| e.to_string())?;
    }
    Ok(buf)
}

// ---------------------------------------------------------------------------
// Overlay window
// ---------------------------------------------------------------------------

pub fn overlay_logical_size(cfg: &config::OverlayConfig) -> (f64, f64) {
    let s = cfg.scale.clamp(0.5, 2.5);
    let (w, h) = match (cfg.style.as_str(), cfg.layout.as_str()) {
        ("list", "horizontal") => (5.0 * 150.0 * s + 24.0, 64.0 * s + 32.0),
        ("list", _) => (200.0 * s + 16.0, 5.0 * 56.0 * s + 32.0),
        (_, "horizontal") => (5.0 * 74.0 * s + 16.0, 70.0 * s + 32.0),
        _ => (74.0 * s + 16.0, 5.0 * 70.0 * s + 32.0),
    };
    // Room for up to three objective timers (they stay transparent when unused).
    match (cfg.objectives, cfg.layout.as_str()) {
        (false, _) => (w, h),
        (true, "horizontal") => (w, h + 34.0 * s),
        (true, _) => (w, h + 3.0 * 34.0 * s),
    }
}

#[cfg_attr(not(windows), allow(unused_variables))]
pub fn create_overlay(app: &AppHandle) -> tauri::Result<()> {
    use tauri::{WebviewUrl, WebviewWindowBuilder};
    let state = app.state::<SharedState>();
    let (w, h) = overlay_logical_size(&state.cfg().overlay);
    let win = WebviewWindowBuilder::new(app, "overlay", WebviewUrl::App("overlay.html".into()))
        .title("LoL Helper Overlay")
        .transparent(true)
        .decorations(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .resizable(false)
        .shadow(false)
        .focused(false)
        .focusable(false)
        .visible(false)
        .inner_size(w, h)
        .build()?;
    // GTK cannot do this on a window that has never been shown; on Windows it is fine.
    #[cfg(windows)]
    let _ = win.set_ignore_cursor_events(true);
    crate::crash::log("overlay window ready");
    if let Err(e) = create_augment_window(app) {
        crate::crash::log(&format!("augment window failed: {e}"));
    }
    Ok(())
}

/// Full-game-size, click-through window for the augment tier badges.
#[cfg_attr(not(windows), allow(unused_variables))]
fn create_augment_window(app: &AppHandle) -> tauri::Result<()> {
    use tauri::{WebviewUrl, WebviewWindowBuilder};
    let state = app.state::<SharedState>();
    let aug = WebviewWindowBuilder::new(app, "augments", WebviewUrl::App("augments.html".into()))
        .title("LoL Helper Augments")
        .transparent(true)
        .decorations(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .resizable(false)
        .shadow(false)
        .focused(false)
        .focusable(false)
        .visible(false)
        .inner_size(960.0, 540.0)
        .build()?;
    #[cfg(windows)]
    let _ = aug.set_ignore_cursor_events(true);
    #[cfg(windows)]
    if let Ok(h) = aug.hwnd() {
        // Keep the badges out of our own screen captures (and stream captures).
        crate::win::window::exclude_from_capture(h.0 as isize, true);
        state.augment_hwnd.store(h.0 as isize, Ordering::Relaxed);
    }
    crate::crash::log("augment window ready");
    Ok(())
}

/// Shows the augment badge window over the game (or the primary screen for a preview).
#[cfg(windows)]
fn place_augment_window(
    app: &AppHandle,
    shared: &Shared,
    game: Option<crate::win::window::GameWindow>,
    st: &mut (bool, Option<(i32, i32, i32, i32)>),
    bump: bool,
) {
    use tauri::{PhysicalPosition, PhysicalSize};
    let Some(win) = app.get_webview_window("augments") else { return };
    let (has_hits, preview, expired) = {
        let v = shared.augments.lock().unwrap();
        (!v.hits.is_empty(), v.preview, v.preview && v.preview_until < shared.now())
    };
    if expired {
        *shared.augments.lock().unwrap() = AugmentView::default();
        let _ = app.emit("helper:augments", AugmentView::default());
    }
    let reference = match game {
        Some(g) => Some((g.x, g.y, g.w, g.h)),
        None if preview => win
            .primary_monitor()
            .ok()
            .flatten()
            .map(|m| (m.position().x, m.position().y, m.size().width as i32, m.size().height as i32)),
        None => None,
    };
    let show = has_hits && !expired && reference.is_some();
    if show {
        let r = reference.unwrap();
        if st.1 != Some(r) {
            let _ = win.set_position(PhysicalPosition::new(r.0, r.1));
            let _ = win.set_size(PhysicalSize::new(r.2 as u32, r.3 as u32));
            st.1 = Some(r);
        }
        if !st.0 {
            let _ = win.show();
            st.0 = true;
        }
        if bump {
            if let Ok(h) = win.hwnd() {
                crate::win::window::bump_topmost(h.0 as isize);
            }
        }
    } else if st.0 {
        let _ = win.hide();
        st.0 = false;
    }
}

#[cfg(windows)]
fn start_overlay_thread(app: AppHandle, shared: SharedState) {
    use crate::win::window::{bump_topmost, find_game_window, game_or_self_focused};
    use tauri::{LogicalSize, PhysicalPosition};

    std::thread::spawn(move || {
        let mut visible = false;
        let mut last_pos: Option<(i32, i32)> = None;
        let mut last_size = (0.0, 0.0);
        let mut last_mode: Option<(bool, bool)> = None;
        let mut ticks = 0u64;
        let mut aug_state = (false, None);
        loop {
            std::thread::sleep(Duration::from_millis(200));
            ticks += 1;
            place_augment_window(
                &app,
                &shared,
                find_game_window().filter(|g| !g.minimized && g.w > 100),
                &mut aug_state,
                ticks % 10 == 5,
            );
            let Some(win) = app.get_webview_window("overlay") else { continue };
            let cfg = shared.cfg();
            let edit = shared.overlay_edit.load(Ordering::Relaxed);
            let (active, real) = {
                let t = shared.tracker.lock().unwrap();
                (t.is_active(), t.is_in_game())
            };
            let game = find_game_window().filter(|g| !g.minimized && g.w > 100);

            // Reference rectangle: game client area, or the primary monitor in preview.
            let reference = match game {
                Some(g) => Some((g.x, g.y, g.w, g.h)),
                None if !real && active => win
                    .primary_monitor()
                    .ok()
                    .flatten()
                    .map(|m| (m.position().x, m.position().y, m.size().width as i32, m.size().height as i32)),
                None => None,
            };
            let focused_ok = !cfg.overlay.hide_when_unfocused || !real || edit || game_or_self_focused(game.as_ref());
            let should_show = cfg.overlay.enabled
                && !shared.overlay_hidden_by_hotkey.load(Ordering::Relaxed)
                && active
                && reference.is_some()
                && focused_ok;

            if should_show {
                let (rx, ry, rw, rh) = reference.unwrap();
                let size = overlay_logical_size(&cfg.overlay);
                if size != last_size {
                    let _ = win.set_size(LogicalSize::new(size.0, size.1));
                    last_size = size;
                }
                // While editing, the user drags the window; don't fight them.
                if !edit {
                    let k = win.scale_factor().unwrap_or(1.0);
                    let (pw, ph) = ((size.0 * k) as i32, (size.1 * k) as i32);
                    let (px, py) = overlay_position(&cfg.overlay, (rx, ry, rw, rh), (pw, ph));
                    if last_pos != Some((px, py)) {
                        let _ = win.set_position(PhysicalPosition::new(px, py));
                        last_pos = Some((px, py));
                    }
                } else {
                    last_pos = None;
                }
                let interactive = edit || cfg.overlay.clickable;
                if last_mode != Some((interactive, edit)) {
                    let _ = win.set_ignore_cursor_events(!interactive);
                    // Never take focus from the game, except while dragging it around.
                    let _ = win.set_focusable(edit);
                    last_mode = Some((interactive, edit));
                }
                if !visible {
                    let _ = win.show();
                    visible = true;
                }
                if ticks % 10 == 0 {
                    if let Ok(h) = win.hwnd() {
                        bump_topmost(h.0 as isize);
                    }
                }
            } else if visible {
                let _ = win.hide();
                visible = false;
            }
            shared.status.lock().unwrap().overlay_visible = visible;
        }
    });
}

/// Top-left corner of the overlay for a preset (left / top / right) or the saved custom spot.
/// `r` is the game client rect, `size` the overlay's physical size.
pub fn overlay_position(o: &config::OverlayConfig, r: (i32, i32, i32, i32), size: (i32, i32)) -> (i32, i32) {
    let (rx, ry, rw, rh) = r;
    let (w, h) = size;
    let fx = |f: f64| (f * rw as f64) as i32;
    let fy = |f: f64| (f * rh as f64) as i32;
    match o.position.as_str() {
        // Left edge, upper middle.
        "left" => (rx + fx(0.004), ry + fy(0.20)),
        // Top centre, below the top edge (the score/time box is top-right).
        "top" => (rx + (rw - w) / 2, ry + fy(0.045)),
        // Right edge, between the scoreboard/kill feed and the minimap.
        "right" => (rx + rw - w - fx(0.004), (ry + fy(0.36)).min(ry + rh - h - fy(0.28)).max(ry)),
        _ => (
            rx + fx(o.x.clamp(0.0, 0.98)),
            ry + fy(o.y.clamp(0.0, 0.98)),
        ),
    }
}

/// Save the overlay's current position (after the user dragged it) as fractions.
pub fn commit_overlay_position(app: &AppHandle, shared: &Shared) -> Result<(), String> {
    let win = app.get_webview_window("overlay").ok_or("overlay missing")?;
    let pos = win.outer_position().map_err(|e| e.to_string())?;
    #[cfg(windows)]
    let reference = crate::win::window::find_game_window()
        .filter(|g| !g.minimized && g.w > 100)
        .map(|g| (g.x, g.y, g.w, g.h));
    #[cfg(not(windows))]
    let reference: Option<(i32, i32, i32, i32)> = None;
    let reference = reference
        .or_else(|| {
            win.primary_monitor()
                .ok()
                .flatten()
                .map(|m| (m.position().x, m.position().y, m.size().width as i32, m.size().height as i32))
        })
        .ok_or("no reference")?;
    let (rx, ry, rw, rh) = reference;
    let mut cfg = shared.config.write().unwrap();
    // Unchanged from the preset spot (edit mode toggled without dragging): keep the preset.
    if cfg.overlay.position != "custom" {
        let size = win.outer_size().map(|s| (s.width as i32, s.height as i32)).unwrap_or((0, 0));
        let (px, py) = overlay_position(&cfg.overlay, reference, size);
        if (px - pos.x).abs() <= 4 && (py - pos.y).abs() <= 4 {
            return Ok(());
        }
    }
    cfg.overlay.position = "custom".into();
    cfg.overlay.x = ((pos.x - rx) as f64 / rw as f64).clamp(0.0, 0.98);
    cfg.overlay.y = ((pos.y - ry) as f64 / rh as f64).clamp(0.0, 0.98);
    config::save(&shared.config_path, &cfg)
}
