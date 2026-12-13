//! Flash timers for the 5 enemies of the current game.

use crate::chat::{Candidate, FlashPing, PingKind};
use crate::live::{flash_cooldown, GameInfo, Objective, Player, COSMIC_INSIGHT_HASTE};
use crate::text::format_mmss;
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum CosmicMode {
    Never,
    /// Assume Cosmic Insight when the enemy runs the Inspiration tree.
    #[default]
    Inspiration,
    Always,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct TrackerSettings {
    pub cosmic_mode: CosmicMode,
    /// Seconds between the enemy flashing and the ping being read (subtracted).
    pub ping_delay: f64,
    /// Warn this many seconds before flash is back (0 = off).
    pub warn_before: f64,
}

impl Default for TrackerSettings {
    fn default() -> Self {
        Self {
            cosmic_mode: CosmicMode::Inspiration,
            ping_delay: 1.5,
            warn_before: 30.0,
        }
    }
}

#[derive(Debug, Clone, Default)]
struct Slot {
    used_at: Option<f64>,
    ready_at: Option<f64>,
    source: String,
    warned: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EnemyView {
    pub index: usize,
    pub champion_id: String,
    pub champion_name: String,
    pub position: String,
    pub has_flash: bool,
    pub flash_slot: u8,
    pub cooldown: f64,
    pub haste: f64,
    pub cosmic_assumed: bool,
    pub boots: bool,
    pub used_at: Option<f64>,
    pub ready_at: Option<f64>,
    /// Seconds until flash is back; 0 when ready / unknown.
    pub remaining: f64,
    pub source: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LogEntry {
    pub game_time: f64,
    pub text: String,
    pub kind: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    /// "idle" | "loading" | "live" | "preview"
    pub phase: String,
    pub in_game: bool,
    pub preview: bool,
    pub game_time: f64,
    pub game_mode: String,
    pub enemies: Vec<EnemyView>,
    pub log: Vec<LogEntry>,
    /// "ORDER" (blue side) / "CHAOS" (red side) / "" (unknown).
    pub my_team: String,
    pub objectives: Vec<ObjectiveView>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ObjectiveView {
    pub kind: String,
    pub side: String,
    pub lane: String,
    pub remaining: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum AlertKind {
    Warn,
    Ready,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Alert {
    pub index: usize,
    pub champion_name: String,
    pub kind: AlertKind,
    pub seconds_left: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub enum GameChange {
    None,
    Started,
    Ended,
}

pub struct Tracker {
    pub settings: TrackerSettings,
    game: Option<GameInfo>,
    real_game: bool,
    /// Roster came from the loading screen; the game clock is not running yet.
    loading: bool,
    game_key: String,
    /// game time at `synced_at` (monotonic seconds)
    synced_time: f64,
    synced_at: f64,
    slots: Vec<Slot>,
    log: VecDeque<LogEntry>,
    preview: bool,
    /// Per enemy champion id: did this player take Cosmic Insight on it in their own
    /// recent games (from enemy scouting)? Cleared for every new match.
    cosmic_hints: std::collections::HashMap<String, bool>,
}

fn demo_game() -> GameInfo {
    let p = |id: &str, name: &str, pos: &str, slot: u8, boots: f64, insp: bool| Player {
        champion_name: name.into(),
        champion_id: id.into(),
        riot_id: String::new(),
        team: "CHAOS".into(),
        position: pos.into(),
        has_flash: slot != 0,
        flash_slot: slot,
        item_haste: boots,
        uses_inspiration: insp,
        is_bot: false,
    };
    GameInfo {
        game_time: 600.0,
        game_mode: "PREVIEW".into(),
        allies: vec![],
        enemies: vec![
            p("Garen", "蓋倫", "TOP", 2, 0.0, false),
            p("LeeSin", "李星", "JUNGLE", 2, 0.0, false),
            p("Ahri", "阿璃", "MIDDLE", 1, 0.0, true),
            p("Jinx", "吉茵珂絲", "BOTTOM", 1, 10.0, false),
            p("Thresh", "瑟雷西", "UTILITY", 1, 0.0, true),
        ],
        self_has_cosmic: false,
        my_team: "ORDER".into(),
        objectives: vec![
            Objective { kind: "baron".into(), side: "ally".into(), lane: String::new(), ends_at: 600.0 + 95.0 },
            Objective { kind: "inhib".into(), side: "enemy".into(), lane: "MID".into(), ends_at: 600.0 + 212.0 },
        ],
    }
}

fn roster_key(g: &GameInfo) -> String {
    let mut ids: Vec<&str> = g.enemies.iter().map(|e| e.champion_id.as_str()).collect();
    ids.sort();
    ids.join(",")
}

impl Default for Tracker {
    fn default() -> Self {
        Self::new(TrackerSettings::default())
    }
}

impl Tracker {
    pub fn new(settings: TrackerSettings) -> Self {
        Self {
            settings,
            game: None,
            real_game: false,
            loading: false,
            game_key: String::new(),
            synced_time: 0.0,
            synced_at: 0.0,
            slots: Vec::new(),
            log: VecDeque::new(),
            preview: false,
            cosmic_hints: Default::default(),
        }
    }

    /// In a real match (loading screen or running).
    pub fn is_in_game(&self) -> bool {
        self.real_game
    }

    /// The game itself is running (Live Client data available).
    pub fn game_mode(&self) -> &str {
        self.game.as_ref().map(|g| g.game_mode.as_str()).unwrap_or("")
    }

    pub fn is_live(&self) -> bool {
        self.real_game && !self.loading
    }

    pub fn is_loading(&self) -> bool {
        self.real_game && self.loading
    }

    /// Roster read from the League client during the loading screen.
    pub fn set_pregame(&mut self, g: GameInfo, now: f64) -> GameChange {
        if self.real_game && (!self.loading || roster_key(&g) == self.game_key) {
            return GameChange::None;
        }
        let names = g
            .enemies
            .iter()
            .map(|e| format!("{}({})", e.champion_name, short_pos(&e.position)))
            .collect::<Vec<_>>()
            .join(" ");
        self.install_game(g, now, true);
        self.cosmic_hints.clear();
        self.loading = true;
        self.push_log("match", format!("載入畫面：已識別敵方 {names}"));
        GameChange::Started
    }

    /// The client left the game phases without the game ever running (dodge, crash).
    pub fn end_pregame(&mut self, now: f64) -> GameChange {
        if self.is_loading() {
            return self.update_game_inner(None, now, true);
        }
        GameChange::None
    }

    pub fn is_active(&self) -> bool {
        self.game.is_some()
    }

    pub fn set_preview(&mut self, on: bool, now: f64) {
        if self.preview == on {
            return;
        }
        self.preview = on;
        if !self.real_game {
            if on {
                let g = demo_game();
                self.install_game(g, now, false);
                // a couple of running timers so the preview looks alive
                self.start_timer(1, self.synced_time - 120.0, "預覽");
                self.start_timer(3, self.synced_time - 250.0, "預覽");
            } else {
                self.clear_game();
            }
        }
    }

    pub fn is_preview(&self) -> bool {
        self.preview && !self.real_game
    }

    fn clear_game(&mut self) {
        self.game = None;
        self.game_key.clear();
        self.slots.clear();
    }

    fn install_game(&mut self, g: GameInfo, now: f64, real: bool) {
        let was_loading = self.loading;
        self.loading = false;
        self.game_key = roster_key(&g);
        self.slots = vec![Slot::default(); g.enemies.len()];
        self.synced_time = g.game_time;
        self.synced_at = now;
        self.real_game = real;
        self.game = Some(g);
        if real && !was_loading {
            self.log.clear();
        }
    }

    /// Feed the latest Live Client data (None when no game is running).
    pub fn update_game(&mut self, info: Option<GameInfo>, now: f64) -> GameChange {
        self.update_game_inner(info, now, false)
    }

    fn update_game_inner(&mut self, info: Option<GameInfo>, now: f64, force_end: bool) -> GameChange {
        match info {
            Some(g) => {
                let key = roster_key(&g);
                if self.is_loading() {
                    // Loading screen -> game running. Same match unless the roster differs.
                    let same = key == self.game_key;
                    self.install_game(g, now, true);
                    if same {
                        self.push_log("match", "遊戲開始".into());
                    } else {
                        self.log.clear();
                        self.push_log("match", "對局開始".into());
                    }
                    return GameChange::Started;
                }
                let new_match = !self.real_game || key != self.game_key || g.game_time + 5.0 < self.synced_time;
                if new_match {
                    let names = g
                        .enemies
                        .iter()
                        .map(|e| format!("{}({})", e.champion_name, short_pos(&e.position)))
                        .collect::<Vec<_>>()
                        .join(" ");
                    self.install_game(g, now, true);
                    self.cosmic_hints.clear();
                    self.push_log("match", format!("對局開始：{names}"));
                    return GameChange::Started;
                }
                // Same match: refresh player info (items change) and resync clock.
                self.synced_time = g.game_time;
                self.synced_at = now;
                self.game = Some(g);
                GameChange::None
            }
            None => {
                // While loading, only the League client phase may end the match.
                if self.is_loading() && !force_end {
                    return GameChange::None;
                }
                if self.real_game {
                    self.real_game = false;
                    self.loading = false;
                    self.clear_game();
                    if self.preview {
                        self.preview = false;
                        self.set_preview(true, now);
                    }
                    return GameChange::Ended;
                }
                GameChange::None
            }
        }
    }

    pub fn game_time(&self, now: f64) -> f64 {
        if self.game.is_none() || self.is_loading() {
            return 0.0;
        }
        self.synced_time + (now - self.synced_at).clamp(0.0, 10.0)
    }

    fn haste_of(&self, p: &Player, self_has_cosmic: bool) -> (f64, bool) {
        let cosmic = match self.settings.cosmic_mode {
            CosmicMode::Never => false,
            CosmicMode::Always => true,
            // Their own history on this champion decides; without it, assume Cosmic
            // Insight whenever they run the Inspiration tree.
            CosmicMode::Inspiration => match self.cosmic_hints.get(&p.champion_id) {
                Some(h) => *h && (p.uses_inspiration || self.loading),
                None => p.uses_inspiration,
            },
        };
        let _ = self_has_cosmic;
        (p.item_haste + if cosmic { COSMIC_INSIGHT_HASTE } else { 0.0 }, cosmic)
    }

    fn cooldown_of(&self, i: usize) -> f64 {
        match &self.game {
            Some(g) => match g.enemies.get(i) {
                Some(p) => flash_cooldown(self.haste_of(p, g.self_has_cosmic).0),
                None => 300.0,
            },
            None => 300.0,
        }
    }

    fn name_of(&self, i: usize) -> String {
        self.game
            .as_ref()
            .and_then(|g| g.enemies.get(i))
            .map(|p| p.champion_name.clone())
            .unwrap_or_default()
    }

    fn push_log(&mut self, kind: &str, text: String) {
        let t = self.synced_time;
        self.log.push_front(LogEntry { game_time: t, text, kind: kind.into() });
        while self.log.len() > 30 {
            self.log.pop_back();
        }
    }

    fn start_timer(&mut self, i: usize, used_at: f64, source: &str) {
        let cd = self.cooldown_of(i);
        if let Some(s) = self.slots.get_mut(i) {
            s.used_at = Some(used_at);
            s.ready_at = Some(used_at + cd);
            s.source = source.into();
            s.warned = false;
        }
    }

    fn remaining(&self, i: usize, now: f64) -> f64 {
        let gt = self.game_time(now);
        self.slots
            .get(i)
            .and_then(|s| s.ready_at)
            .map(|r| (r - gt).max(0.0))
            .unwrap_or(0.0)
    }

    /// Names the chat parser should look for (enemies first, then allies).
    pub fn candidates(&self) -> Vec<Candidate> {
        let Some(g) = &self.game else { return vec![] };
        let names = |p: &Player| {
            let mut v = vec![p.champion_name.clone()];
            if !p.champion_id.is_empty() && p.champion_id != p.champion_name {
                v.push(p.champion_id.clone());
            }
            v
        };
        let mut c: Vec<Candidate> = g
            .enemies
            .iter()
            .enumerate()
            .map(|(i, p)| Candidate { index: i, is_enemy: true, names: names(p) })
            .collect();
        c.extend(g.allies.iter().map(|p| Candidate { index: 0, is_enemy: false, names: names(p) }));
        c
    }

    /// Apply a ping read from chat. Returns true when a timer changed.
    /// `seen_ago`: how many seconds before `now` the message first appeared on screen.
    pub fn apply_ping(&mut self, ping: &FlashPing, now: f64, seen_ago: f64) -> bool {
        let i = ping.enemy_index;
        if i >= self.slots.len() {
            return false;
        }
        let gt = self.game_time(now);
        let cd = self.cooldown_of(i);
        let name = self.name_of(i);
        match &ping.kind {
            PingKind::Used => {
                let used_at = ping
                    .chat_time
                    .filter(|t| *t <= gt + 2.0 && *t > gt - 60.0)
                    .unwrap_or(gt - seen_ago.clamp(0.0, 15.0) - self.settings.ping_delay);
                if ping.chat_time.map(|t| t < gt - cd).unwrap_or(false) {
                    return false; // stale message from chat history
                }
                // Every report restarts the timer (the newest report wins).
                let restarted = self.remaining(i, now) > 0.0;
                self.start_timer(i, used_at, "聊天");
                self.push_log(
                    "chat",
                    format!(
                        "{name} 閃現{}（聊天辨識）→ {} 回來",
                        if restarted { " 重新計時" } else { "已使用" },
                        format_mmss(used_at + cd)
                    ),
                );
                true
            }
            PingKind::ReadyAt { at } => {
                let at = *at;
                if at < gt - 5.0 || at > gt + cd + 30.0 {
                    return false;
                }
                let s = &self.slots[i];
                if s.ready_at.map(|r| (r - at).abs() < 3.0).unwrap_or(false) {
                    return false;
                }
                self.start_timer(i, at - cd, "聊天");
                self.slots[i].ready_at = Some(at);
                self.push_log("chat", format!("{name} 閃現 {} 回來（聊天辨識）", format_mmss(at)));
                true
            }
            PingKind::Ready => {
                if self.remaining(i, now) > 0.0 {
                    self.slots[i] = Slot::default();
                    self.push_log("chat", format!("{name} 閃現已就緒（聊天辨識）"));
                    return true;
                }
                false
            }
        }
    }

    /// From enemy scouting: whether this enemy usually takes Cosmic Insight on the
    /// champion they are playing. Running timers keep their start and get the new length.
    pub fn set_cosmic_hint(&mut self, champion_id: &str, has: bool) {
        self.cosmic_hints.insert(champion_id.to_string(), has);
        let n = self.slots.len();
        for i in 0..n {
            if let (Some(used), true) = (self.slots[i].used_at, self.name_matches(i, champion_id)) {
                let cd = self.cooldown_of(i);
                self.slots[i].ready_at = Some(used + cd);
            }
        }
    }

    /// Enemies' Riot IDs ("name#tag") as reported by the game, in enemy order.
    pub fn enemy_riot_ids(&self) -> Vec<String> {
        self.game.as_ref().map(|g| g.enemies.iter().map(|p| p.riot_id.clone()).collect()).unwrap_or_default()
    }

    fn name_matches(&self, i: usize, champion_id: &str) -> bool {
        self.game.as_ref().and_then(|g| g.enemies.get(i)).map(|p| p.champion_id == champion_id).unwrap_or(false)
    }

    /// Hotkey / click: start the timer now, or clear it if one is running.
    pub fn toggle(&mut self, i: usize, now: f64) -> bool {
        if i >= self.slots.len() {
            return false;
        }
        let name = self.name_of(i);
        if self.remaining(i, now) > 0.0 {
            self.slots[i] = Slot::default();
            self.push_log("manual", format!("{name} 閃現計時已清除"));
        } else {
            let gt = self.game_time(now);
            self.start_timer(i, gt, "手動");
            let r = self.slots[i].ready_at.unwrap_or(gt);
            self.push_log("manual", format!("{name} 閃現已使用（手動）→ {} 回來", format_mmss(r)));
        }
        true
    }

    pub fn reset(&mut self, i: usize) {
        if let Some(s) = self.slots.get_mut(i) {
            *s = Slot::default();
        }
    }

    pub fn reset_all(&mut self) {
        for s in self.slots.iter_mut() {
            *s = Slot::default();
        }
    }

    /// Nudge a running timer by `delta` seconds (positive = flash comes back later).
    pub fn adjust(&mut self, i: usize, delta: f64, now: f64) {
        let gt = self.game_time(now);
        if let Some(s) = self.slots.get_mut(i) {
            match s.ready_at {
                Some(r) if r > gt => {
                    s.ready_at = Some(r + delta);
                    s.used_at = s.used_at.map(|u| u + delta);
                    if r + delta > gt + 1.0 {
                        s.warned = false;
                    }
                }
                _ if delta > 0.0 => {
                    let cd = 300.0f64.min(delta);
                    s.used_at = Some(gt - 300.0 + cd);
                    s.ready_at = Some(gt + cd);
                    s.source = "手動".into();
                    s.warned = false;
                }
                _ => {}
            }
        }
    }

    /// Advance alerts. Call a few times per second.
    pub fn tick(&mut self, now: f64) -> Vec<Alert> {
        let gt = self.game_time(now);
        let warn = self.settings.warn_before;
        let mut alerts = Vec::new();
        for i in 0..self.slots.len() {
            let Some(r) = self.slots[i].ready_at else { continue };
            let left = r - gt;
            if warn > 0.0 && !self.slots[i].warned && left <= warn && left > 1.0 {
                self.slots[i].warned = true;
                alerts.push(Alert { index: i, champion_name: self.name_of(i), kind: AlertKind::Warn, seconds_left: left });
            }
            if left <= 0.0 {
                let name = self.name_of(i);
                self.slots[i] = Slot::default();
                self.push_log("ready", format!("{name} 閃現好了"));
                alerts.push(Alert { index: i, champion_name: name, kind: AlertKind::Ready, seconds_left: 0.0 });
            }
        }
        alerts
    }

    pub fn snapshot(&self, now: f64) -> Snapshot {
        let gt = self.game_time(now);
        let enemies = match &self.game {
            None => vec![],
            Some(g) => g
                .enemies
                .iter()
                .enumerate()
                .map(|(i, p)| {
                    let (haste, cosmic) = self.haste_of(p, g.self_has_cosmic);
                    let s = self.slots.get(i).cloned().unwrap_or_default();
                    EnemyView {
                        index: i,
                        champion_id: p.champion_id.clone(),
                        champion_name: p.champion_name.clone(),
                        position: p.position.clone(),
                        has_flash: p.has_flash,
                        flash_slot: p.flash_slot,
                        cooldown: flash_cooldown(haste),
                        haste,
                        cosmic_assumed: cosmic,
                        boots: p.item_haste > 0.0,
                        used_at: s.used_at,
                        ready_at: s.ready_at,
                        remaining: s.ready_at.map(|r| (r - gt).max(0.0)).unwrap_or(0.0),
                        source: s.source,
                    }
                })
                .collect(),
        };
        let phase = if self.is_loading() {
            "loading"
        } else if self.real_game {
            "live"
        } else if self.is_preview() {
            "preview"
        } else {
            "idle"
        };
        Snapshot {
            phase: phase.into(),
            in_game: self.real_game,
            preview: self.is_preview(),
            game_time: gt,
            game_mode: self.game.as_ref().map(|g| g.game_mode.clone()).unwrap_or_default(),
            enemies,
            log: self.log.iter().cloned().collect(),
            my_team: self.game.as_ref().map(|g| g.my_team.clone()).unwrap_or_default(),
            objectives: self
                .game
                .as_ref()
                .map(|g| {
                    g.objectives
                        .iter()
                        .map(|o| ObjectiveView {
                            kind: o.kind.clone(),
                            side: o.side.clone(),
                            lane: o.lane.clone(),
                            remaining: o.ends_at - gt,
                        })
                        .filter(|o| o.remaining > 0.0)
                        .collect()
                })
                .unwrap_or_default(),
        }
    }

    /// Text to paste into team chat, e.g. "犽宿 F 19:04 | 李星 F 31:41".
    pub fn summary_text(&self, now: f64) -> String {
        let snap = self.snapshot(now);
        let parts: Vec<String> = snap
            .enemies
            .iter()
            .filter(|e| e.remaining > 0.0)
            .map(|e| format!("{} 閃 {}", e.champion_name, format_mmss(e.ready_at.unwrap_or(0.0))))
            .collect();
        if parts.is_empty() {
            "敵方閃現全部可用".to_string()
        } else {
            parts.join(" | ")
        }
    }
}

pub fn short_pos(p: &str) -> &'static str {
    match p {
        "TOP" => "上",
        "JUNGLE" => "野",
        "MIDDLE" => "中",
        "BOTTOM" => "下",
        "UTILITY" => "輔",
        _ => "?",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chat::parse_line;
    use crate::live::parse_all_game_data;

    fn game() -> GameInfo {
        let v: serde_json::Value =
            serde_json::from_str(include_str!("../testdata/allgamedata.json")).unwrap();
        parse_all_game_data(&v).unwrap()
    }

    #[test]
    fn chat_ping_restarts_timer() {
        let mut t = Tracker::default();
        assert_eq!(t.update_game(Some(game()), 0.0), GameChange::Started);
        let ping = parse_line("Dondo ( 凱 莎 ) : 宿 已 用 閃 現", &t.candidates()).unwrap();
        assert_eq!(ping.enemy_index, 1);
        assert!(t.apply_ping(&ping, 0.0, 0.0));
        // Yasuo: boots (10) + inspiration -> cosmic (18) = 28 haste -> 234.4s
        let s = t.snapshot(0.0);
        assert!((s.enemies[1].remaining - (234.375 - 1.5)).abs() < 0.01);
        // a new report restarts the timer from the new time
        assert!(t.apply_ping(&ping, 5.0, 0.0));
        let s = t.snapshot(5.0);
        assert!((s.enemies[1].remaining - (234.375 - 1.5)).abs() < 0.01);
    }

    #[test]
    fn alerts_fire() {
        let mut t = Tracker::default();
        t.update_game(Some(game()), 0.0);
        t.toggle(0, 0.0);
        // Lee Sin, no haste: 300s
        let mut g = game();
        g.game_time += 275.0;
        t.update_game(Some(g.clone()), 275.0);
        let a = t.tick(275.0);
        assert_eq!(a.len(), 1);
        assert_eq!(a[0].kind, AlertKind::Warn);
        g.game_time += 26.0;
        t.update_game(Some(g), 301.0);
        let a = t.tick(301.0);
        assert_eq!(a[0].kind, AlertKind::Ready);
        assert_eq!(t.snapshot(301.0).enemies[0].remaining, 0.0);
    }

    #[test]
    fn new_match_resets() {
        let mut t = Tracker::default();
        t.update_game(Some(game()), 0.0);
        t.toggle(0, 0.0);
        assert_eq!(t.update_game(None, 1.0), GameChange::Ended);
        assert_eq!(t.update_game(Some(game()), 2.0), GameChange::Started);
        assert_eq!(t.snapshot(2.0).enemies[0].remaining, 0.0);
    }

    #[test]
    fn preview_mode() {
        let mut t = Tracker::default();
        t.set_preview(true, 0.0);
        let s = t.snapshot(0.0);
        assert!(s.preview && !s.in_game);
        assert_eq!(s.enemies.len(), 5);
        assert!(s.enemies[1].remaining > 0.0);
        // real game overrides preview
        t.update_game(Some(game()), 1.0);
        assert!(!t.snapshot(1.0).preview);
    }

    #[test]
    fn loading_screen_then_live() {
        let mut t = Tracker::default();
        let mut pre = game();
        pre.game_time = 0.0;
        // LCU lists enemies in a different order than the live API
        pre.enemies.reverse();
        assert_eq!(t.set_pregame(pre.clone(), 0.0), GameChange::Started);
        let s = t.snapshot(5.0);
        assert_eq!(s.phase, "loading");
        assert_eq!(s.enemies.len(), 2);
        assert_eq!(s.game_time, 0.0);
        // live API failures during loading do not end the match
        assert_eq!(t.update_game(None, 6.0), GameChange::None);
        assert_eq!(t.set_pregame(pre, 7.0), GameChange::None);
        // game starts: same roster, log kept
        assert_eq!(t.update_game(Some(game()), 60.0), GameChange::Started);
        let s = t.snapshot(60.0);
        assert_eq!(s.phase, "live");
        assert!(s.log.iter().any(|l| l.text.starts_with("載入畫面")));
        // a later pregame payload is ignored while live
        assert_eq!(t.set_pregame(game(), 61.0), GameChange::None);
    }

    #[test]
    fn dodge_during_loading_ends() {
        let mut t = Tracker::default();
        t.set_pregame(game(), 0.0);
        assert_eq!(t.end_pregame(1.0), GameChange::Ended);
        assert_eq!(t.snapshot(1.0).phase, "idle");
    }

    #[test]
    fn summary() {
        let mut t = Tracker::default();
        t.update_game(Some(game()), 0.0);
        t.toggle(0, 0.0);
        assert_eq!(t.summary_text(0.0), "李星 閃 10:38");
    }
}
