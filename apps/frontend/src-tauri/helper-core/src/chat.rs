//! Turning OCR'd chat lines into flash events.
//!
//! In-game, when a teammate alt/shift-clicks an enemy summoner spell, team chat shows
//! something like `玩家 (凱莎): 犽宿 已使用閃現` (or `犽宿 閃現 12:34` when the
//! cooldown is known). Windows OCR on game chat is noisy: enemy names (drawn in red)
//! frequently lose characters (`犽宿` -> `宿`, `艾妮維亞` -> `妮亞`), so names are matched
//! against the closed set of the 10 champions in the current game.

use crate::text::{self, cjk_only, find_times, fix_digits, latin_only, lcs, normalize, normalize_name};
use serde::Serialize;
use std::collections::VecDeque;

/// A champion in the current game, as known to the matcher.
#[derive(Debug, Clone)]
pub struct Candidate {
    /// Index into the enemy list (only meaningful for enemies).
    pub index: usize,
    pub is_enemy: bool,
    /// Every name the chat might use: localised name, English name, id ...
    pub names: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum PingKind {
    /// "X 已使用閃現" – flash was just used.
    Used,
    /// "X 閃現 12:34" – flash will be ready at this game time.
    ReadyAt { at: f64 },
    /// "X 閃現 可用 / 就緒" – flash is up.
    Ready,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FlashPing {
    pub enemy_index: usize,
    pub kind: PingKind,
    /// Chat timestamp at the start of the line (if chat timestamps are enabled).
    pub chat_time: Option<f64>,
    /// 0..1 – how sure the name match is.
    pub confidence: f64,
    pub raw: String,
}

const FLASH_KEYWORDS: &[&str] = &["閃現", "flash", "점멸", "フラッシュ", "flasha", "destello", "blitz"];
const USED_WORDS: &[&str] = &["已使用", "已用", "使用了", "使用", "used", "사용", "使った"];
const READY_WORDS: &[&str] = &["就緒", "準備好", "可用", "已冷卻", "好了", "ready", "준비", "available"];
const ALL_CHAT_MARKERS: &[&str] = &["[所有人]", "[全部]", "[all]", "[전체]", "所有人]"];

fn find_keyword(line: &str) -> Option<(usize, usize)> {
    // returns (char index, char len)
    for kw in FLASH_KEYWORDS {
        if let Some(byte) = line.find(kw) {
            let idx = line[..byte].chars().count();
            return Some((idx, kw.chars().count()));
        }
    }
    // OCR sometimes splits "閃現" with a junk char in between.
    let chars: Vec<char> = line.chars().collect();
    for i in 0..chars.len() {
        if chars[i] == '閃' && chars.get(i + 2) == Some(&'現') {
            return Some((i, 3));
        }
    }
    None
}

fn contains_any(s: &str, words: &[&str]) -> bool {
    words.iter().any(|w| s.contains(w))
}

/// Score how well `segment` (text just before the flash keyword) refers to a name.
/// Returns (score in 0..1, includes last char of name, matched chars).
fn score_name(segment: &str, name: &str) -> (f64, bool, usize) {
    let name_n = normalize_name(name);
    let is_cjk_name = name_n.chars().any(text::is_cjk);
    let (seg, name_n) = if is_cjk_name {
        (cjk_only(segment), cjk_only(&name_n))
    } else {
        (latin_only(segment), latin_only(&name_n))
    };
    if name_n.is_empty() || seg.is_empty() {
        return (0.0, false, 0);
    }
    let name_chars: Vec<char> = name_n.chars().collect();
    if seg.contains(&name_n) {
        return (1.0, true, name_chars.len());
    }
    let seg_chars: Vec<char> = seg.chars().collect();
    // The name sits right before the keyword, so look at the tail of the segment.
    let window = name_chars.len() + 2;
    let tail = &seg_chars[seg_chars.len().saturating_sub(window)..];
    let m = lcs(&name_chars, tail);
    if m == 0 {
        return (0.0, false, 0);
    }
    if !is_cjk_name && m < name_chars.len().min(3) {
        return (0.0, false, 0);
    }
    let last = *name_chars.last().unwrap();
    let has_last = tail.contains(&last);
    (m as f64 / name_chars.len() as f64, has_last, m)
}

/// Parse one OCR'd chat line. `candidates` contains enemies and allies.
pub fn parse_line(raw: &str, candidates: &[Candidate]) -> Option<FlashPing> {
    let line = normalize(raw);
    if contains_any(&line, ALL_CHAT_MARKERS) {
        return None;
    }
    let (kw_idx, kw_len) = find_keyword(&line)?;
    let chars: Vec<char> = line.chars().collect();

    // Leading chat timestamp e.g. "[12:34]" or "12:34".
    let chat_time = find_times(&fix_digits(&chars[..kw_idx.min(8)].iter().collect::<String>()))
        .into_iter()
        .find(|(i, _)| *i <= 2)
        .map(|(_, t)| t);

    // Message body = after the last ':' before the keyword ("Sender (Champ): body").
    let colon = chars[..kw_idx].iter().rposition(|c| *c == ':');
    let body_start = colon.map(|c| c + 1).unwrap_or(0);
    let mut segment: String = chars[body_start..kw_idx].iter().collect();
    let after: String = chars[kw_idx + kw_len..].iter().collect();

    let used_marker = contains_any(&segment, USED_WORDS) || contains_any(&after, USED_WORDS);
    let ready_marker = contains_any(&after, READY_WORDS);
    for w in USED_WORDS.iter().chain(["已"].iter()) {
        segment = segment.replace(w, "");
    }
    if colon.is_none() {
        // No header separator found: drop any "(...)" sender-champion part.
        if let Some(p) = segment.rfind(|c| c == ')' || c == '(') {
            segment = segment[p + 1..].to_string();
        }
    }

    // Score all candidates.
    let mut scored: Vec<(f64, bool, usize, &Candidate)> = candidates
        .iter()
        .map(|cand| {
            let best = cand
                .names
                .iter()
                .map(|n| score_name(&segment, n))
                .fold((0.0, false, 0), |acc, s| if s.0 > acc.0 { s } else { acc });
            (best.0, best.1, best.2, cand)
        })
        .filter(|(s, has_last, m, _)| *s > 0.0 && (*has_last || *m >= 2))
        .collect();
    scored.sort_by(|a, b| {
        b.0.partial_cmp(&a.0)
            .unwrap()
            .then(b.1.cmp(&a.1))
            .then(b.2.cmp(&a.2))
    });
    if scored.is_empty() {
        // Tab-click pings always write the exact champion name, so with a "Sender:" header
        // a same-length reading that keeps some characters in place is still telling
        // (`芝可字 閃現` for `薇可絲`), as long as only one champion fits.
        let best = colon.and_then(|_| positional_match(&segment, candidates))?;
        if !best.is_enemy {
            return None;
        }
        return Some(make_ping(best.index, &after, used_marker, ready_marker, chat_time, 0.4, raw));
    }
    let (score, has_last, matched, best) = *scored.first()?;
    if !best.is_enemy {
        return None; // pinging an ally's spell
    }
    // Ambiguous between two champions with identical evidence -> skip.
    if let Some(second) = scored.get(1) {
        if (second.0 - score).abs() < 1e-9 && second.1 == has_last && second.2 == matched {
            return None;
        }
    }
    // Without a header colon we only accept strong matches.
    if colon.is_none() && score < 0.99 {
        return None;
    }

    let mut confidence = score;
    if used_marker {
        confidence = (confidence + 0.2).min(1.0);
    }
    Some(make_ping(best.index, &after, used_marker, ready_marker, chat_time, confidence, raw))
}

fn make_ping(
    enemy_index: usize,
    after: &str,
    used_marker: bool,
    ready_marker: bool,
    chat_time: Option<f64>,
    confidence: f64,
    raw: &str,
) -> FlashPing {
    let ready_time = find_times(&fix_digits(after)).into_iter().map(|(_, t)| t).next();
    let kind = if let Some(at) = ready_time {
        PingKind::ReadyAt { at }
    } else if ready_marker && !used_marker {
        PingKind::Ready
    } else {
        PingKind::Used
    };
    FlashPing {
        enemy_index,
        kind,
        chat_time,
        confidence,
        raw: raw.to_string(),
    }
}

/// The one champion whose CJK name has the same length as the segment and the most
/// characters in the same positions (at least a third of them).
fn positional_match<'a>(segment: &str, candidates: &'a [Candidate]) -> Option<&'a Candidate> {
    let seg: Vec<char> = cjk_only(segment).chars().collect();
    if seg.len() < 2 {
        return None;
    }
    let mut best: Option<(usize, &Candidate)> = None;
    let mut tie = false;
    for cand in candidates {
        let score = cand
            .names
            .iter()
            .map(|n| {
                let name: Vec<char> = cjk_only(&normalize_name(n)).chars().collect();
                if name.len() != seg.len() {
                    return 0;
                }
                let same = name.iter().zip(&seg).filter(|(a, b)| a == b).count();
                if same * 3 >= name.len() {
                    same
                } else {
                    0
                }
            })
            .max()
            .unwrap_or(0);
        if score == 0 {
            continue;
        }
        match best {
            Some((b, _)) if score < b => {}
            Some((b, prev)) if score == b => tie |= prev.index != cand.index || prev.is_enemy != cand.is_enemy,
            _ => {
                best = Some((score, cand));
                tie = false;
            }
        }
    }
    if tie {
        None
    } else {
        best.map(|(_, c)| c)
    }
}

/// Tracks which chat lines are currently visible so each message is only acted on once.
///
/// Chat messages stay on screen for several seconds and are re-OCR'd every pass (often
/// with slightly different errors). A line counts as new only if nothing similar was
/// seen recently. If many unseen lines appear at once (the player opened chat history),
/// they are treated as history and ignored.
pub struct ChatDedupe {
    recent: VecDeque<Seen>,
    pass: u64,
    pub memory_secs: f64,
    pub burst_limit: usize,
}

struct Seen {
    text: String,
    key: String,
    first_seen: f64,
    last_seen: f64,
    /// OCR pass in which this line was last read.
    last_pass: u64,
}

/// A line read within this many passes is taken to be still on screen.
const ON_SCREEN_PASSES: u64 = 3;

impl Default for ChatDedupe {
    fn default() -> Self {
        Self {
            recent: VecDeque::new(),
            pass: 0,
            memory_secs: 20.0,
            burst_limit: 4,
        }
    }
}

/// Semantic key of a parsed line: two OCR readings are only the "same message" if they
/// also mean the same thing (otherwise `宿已用閃現` and `星已用閃現` would merge).
pub fn ping_key(p: &Option<FlashPing>) -> String {
    match p {
        None => String::new(),
        Some(p) => match &p.kind {
            PingKind::Used => format!("{}:used", p.enemy_index),
            PingKind::Ready => format!("{}:ready", p.enemy_index),
            PingKind::ReadyAt { at } => format!("{}:at{}", p.enemy_index, *at as i64),
        },
    }
}

/// A line that has not been acted on yet, with the earliest moment it was on screen.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FreshLine {
    pub index: usize,
    /// When this message first appeared, possibly as an earlier, garbled reading that did
    /// not parse yet. Timers should start from here, not from "now".
    pub first_seen: f64,
}

impl ChatDedupe {
    pub fn reset(&mut self) {
        self.recent.clear();
    }

    /// `lines` are (raw text, semantic key) from top to bottom of the chat box. `now` is
    /// monotonic seconds of the capture. Returns the lines that were not handled before.
    ///
    /// A message that is read with a new meaning (it did not parse on the previous pass, or
    /// parsed as something else) counts as new, so a ping is not lost because its first
    /// reading was garbled. When many lines appear at once (the chat history opened) only
    /// lines below the last already-known line are taken, since new messages arrive at the
    /// bottom and history appears above.
    pub fn new_lines(&mut self, lines: &[(String, String)], now: f64) -> Vec<FreshLine> {
        self.pass += 1;
        let pass = self.pass;
        self.recent.retain(|s| now - s.last_seen <= self.memory_secs);
        let normalized: Vec<String> = lines.iter().map(|(l, _)| normalize(l)).collect();
        let mut fresh: Vec<FreshLine> = Vec::new();
        let mut last_known: Option<usize> = None;
        // Each remembered line can account for one line of this pass only, so the same
        // message sent twice ("墨菲特 閃現" pinged again) shows up as a second, new line.
        let mut used = vec![false; self.recent.len()];
        for (i, n) in normalized.iter().enumerate() {
            if n.chars().count() < 2 {
                continue;
            }
            let key = &lines[i].1;
            let same = |s: &Seen| s.key == *key && (s.text == *n || text::similarity(&s.text, n) >= 0.75);
            // Prefer a line that was on screen just now, then one seen earlier (chat
            // history shown again after it faded).
            let on_screen = (0..self.recent.len()).find(|&j| {
                !used[j] && self.recent[j].last_pass + ON_SCREEN_PASSES > pass && same(&self.recent[j])
            });
            let matched = on_screen.or_else(|| (0..self.recent.len()).find(|&j| !used[j] && same(&self.recent[j])));
            if let Some(j) = matched {
                used[j] = true;
                let s = &mut self.recent[j];
                s.last_seen = now;
                s.last_pass = pass;
                last_known = Some(i);
                continue;
            }
            // Earliest sighting of this message under a reading that did not mean
            // something else (unparsed, or the same meaning).
            let mut first_seen = now;
            for s in self.recent.iter() {
                if (s.key == *key || s.key.is_empty())
                    && now - s.first_seen <= 12.0
                    && (s.text == *n || text::similarity(&s.text, n) >= 0.75)
                {
                    first_seen = first_seen.min(s.first_seen);
                }
            }
            fresh.push(FreshLine { index: i, first_seen });
        }
        for f in &fresh {
            self.recent.push_back(Seen {
                text: normalized[f.index].clone(),
                key: lines[f.index].1.clone(),
                first_seen: f.first_seen,
                last_seen: now,
                last_pass: pass,
            });
        }
        while self.recent.len() > 300 {
            self.recent.pop_front();
        }
        if fresh.len() > self.burst_limit {
            match last_known {
                Some(k) => fresh.retain(|f| f.index > k),
                None => fresh.clear(),
            }
            if fresh.len() > self.burst_limit {
                fresh.clear();
            }
        }
        fresh
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cands(enemies: &[&str], allies: &[&str]) -> Vec<Candidate> {
        let mut v: Vec<Candidate> = enemies
            .iter()
            .enumerate()
            .map(|(i, n)| Candidate { index: i, is_enemy: true, names: vec![n.to_string()] })
            .collect();
        v.extend(allies.iter().map(|n| Candidate { index: 0, is_enemy: false, names: vec![n.to_string()] }));
        v
    }

    fn game1() -> Vec<Candidate> {
        cands(
            &["剛普朗克", "李星", "艾妮維亞", "犽宿", "露璐"],
            &["凱莎", "歐拉夫", "莉安娜", "卡蜜兒", "札克"],
        )
    }

    #[test]
    fn real_log_lines_game1() {
        let c = game1();
        let p = parse_line("晨 如 夢 糽 麈 中 ( 莉 安 ) : 妮 亞 已 使 用 閃 現", &c).unwrap();
        assert_eq!(p.enemy_index, 2);
        assert_eq!(p.kind, PingKind::Used);
        assert_eq!(parse_line("Don • ( 凱 莎 ) : 宿 已 閃 現", &c).unwrap().enemy_index, 3);
        assert_eq!(parse_line("無 冠 名 人 唐 ( 拉 夫 ) : 宿 已 使 用 閃 現", &c).unwrap().enemy_index, 3);
        assert_eq!(parse_line("無 冠 名 人 唐 ( 拉 夫 ):: ; 星 閃 現", &c).unwrap().enemy_index, 1);
        assert_eq!(parse_line("Dondo ( 凱 莎 ) : 宿 己 使 用 閃 現", &c).unwrap().enemy_index, 3);
        assert_eq!(parse_line("Dondo ( 凱 莎 ) : 宿 已 用 閁 現 一", &c).unwrap().enemy_index, 3);
    }

    #[test]
    fn real_log_lines_game2() {
        let c = cands(&["沃維克", "莉莉亞", "塔隆", "犽宿", "露璐"], &["凱莎", "歐拉夫"]);
        assert_eq!(parse_line("無 冠 名 人 唐 ( 拉 夫 ) : 〕 亞 閃 現", &c).unwrap().enemy_index, 1);
    }

    #[test]
    fn ignores_self_pings_and_noise() {
        let c = game1();
        assert!(parse_line("Don ( 凱 莎 ) : 已 用 閃 現", &c).is_none());
        assert!(parse_line("晨 如 夢 糽 麈 中 ( 依 ) : 已 用 閃 現", &c).is_none());
        assert!(parse_line("TI Fuker( 卡 (兒): 閃 現 常 見 酉", &c).is_none());
        assert!(parse_line("TI Fuker(äÆ): 臺 ; 已 用 閃 現", &c).is_none());
        assert!(parse_line("Dondo ( 凱 莎 ) : 宿 已 用 虛 弱", &c).is_none());
        assert!(parse_line("晨 如 夢 糽 麈 中 ( 依 Ⅱ 已 用 閃 現", &c).is_none());
        assert!(parse_line("TI 閁 現", &c).is_none());
        assert!(parse_line("[所有人] 犽宿 (犽宿): 犽宿 閃現", &c).is_none());
    }

    #[test]
    fn garbled_names_from_real_screenshot() {
        // Enemy names are small red text; OCR often keeps only the middle character.
        let c = cands(&["薇可絲", "李星", "犽宿", "露璐", "剛普朗克"], &["札克", "凱莎"]);
        let p = parse_line("坑友神人 (札克): 芝可字 閃現", &c).unwrap();
        assert_eq!(p.enemy_index, 0);
        assert_eq!(p.kind, PingKind::Used);
        assert_eq!(parse_line("坑友神入 {札克): 趟可說 閃狐一", &c), None); // keyword lost
        assert_eq!(parse_line("坑友神入 (札克): 相加螞 閃現", &c), None); // nothing in place
        // unrelated chat that happens to contain the keyword
        assert_eq!(parse_line("Dondo (凱莎): 沒有 閃現", &c), None);
    }

    #[test]
    fn rejects_ally_targets() {
        let c = game1();
        assert!(parse_line("Dondo (凱莎): 卡蜜兒 已使用閃現", &c).is_none());
    }

    #[test]
    fn timed_and_ready_pings() {
        let c = game1();
        let p = parse_line("Dondo (凱莎): 犽宿 閃現 12:34", &c).unwrap();
        assert_eq!(p.kind, PingKind::ReadyAt { at: 754.0 });
        let p = parse_line("[05:37] Dondo (凱莎): 犽宿 已使用閃現", &c).unwrap();
        assert_eq!(p.chat_time, Some(337.0));
        let p = parse_line("Dondo (凱莎): 犽宿 閃現 已就緒", &c).unwrap();
        assert_eq!(p.kind, PingKind::Ready);
    }

    #[test]
    fn english_client() {
        let c = cands(&["Lee Sin", "Ahri", "Yasuo"], &["Kai'Sa"]);
        let p = parse_line("Dondo (Kai'Sa): Yasuo Flash", &c).unwrap();
        assert_eq!(p.enemy_index, 2);
        let p = parse_line("Dondo (Kai'Sa): LeeSin used Flash", &c).unwrap();
        assert_eq!(p.enemy_index, 0);
    }

    #[test]
    fn dedupe_lines() {
        let mut d = ChatDedupe::default();
        let c = game1();
        let mk = |s: &str| {
            let p = parse_line(s, &c);
            vec![(s.to_string(), ping_key(&p))]
        };
        let idx = |v: Vec<FreshLine>| v.into_iter().map(|f| f.index).collect::<Vec<_>>();
        let a = mk("Dondo ( 凱 莎 ) : 宿 已 用 閃 現");
        assert_eq!(idx(d.new_lines(&a, 0.0)), vec![0]);
        // same line re-OCR'd slightly differently
        assert!(d.new_lines(&mk("Dond0 ( 凱 莎 ) : 宿 已 用 閃 現"), 0.5).is_empty());
        // a different enemy from the same sender is a new message
        assert_eq!(idx(d.new_lines(&mk("Dondo ( 凱 莎 ) : 星 已 用 閃 現"), 1.0)), vec![0]);
        // after it has been gone for a while, the same text counts as new again
        assert_eq!(idx(d.new_lines(&a, 60.0)), vec![0]);
    }

    #[test]
    fn garbled_first_reading_keeps_its_time() {
        let mut d = ChatDedupe::default();
        let c = game1();
        let line = |s: &str| {
            let p = parse_line(s, &c);
            (s.to_string(), ping_key(&p))
        };
        // First pass: the name is unreadable, so nothing parses.
        let first = d.new_lines(&[line("坑友神人 (札克): 芝可字 閃現")], 10.0);
        assert_eq!(first.len(), 1);
        assert!(parse_line("坑友神人 (札克): 芝可字 閃現", &c).is_none());
        // Three seconds later it is read correctly: it is acted on, timed from 10.0.
        let later = d.new_lines(&[line("坑友神人 (札克): 犽宿 閃現")], 13.0);
        assert_eq!(later, vec![FreshLine { index: 0, first_seen: 10.0 }]);
        // and not again.
        assert!(d.new_lines(&[line("坑友神人 (札克): 犽宿 閃現")], 13.5).is_empty());
    }

    #[test]
    fn same_ping_sent_again_counts() {
        let mut d = ChatDedupe::default();
        let c = cands(&["墨菲特", "法洛士"], &["札克"]);
        let ping = "坑友神人 (札克): 墨菲特 閃現";
        let line = (ping.to_string(), ping_key(&parse_line(ping, &c)));
        assert_eq!(d.new_lines(&[line.clone()], 0.0).len(), 1);
        assert!(d.new_lines(&[line.clone()], 0.4).is_empty());
        // pinged again: the same text twice on screen
        let got = d.new_lines(&[line.clone(), line.clone()], 0.8);
        assert_eq!(got.iter().map(|f| f.index).collect::<Vec<_>>(), vec![1]);
        assert!(d.new_lines(&[line.clone(), line.clone()], 1.2).is_empty());
        // one reading drops out for a pass: no false new line when it comes back
        assert!(d.new_lines(&[line.clone()], 1.6).is_empty());
        assert!(d.new_lines(&[line.clone(), line.clone()], 2.0).is_empty());
    }

    #[test]
    fn new_ping_survives_history_burst() {
        let mut d = ChatDedupe::default();
        let shown = ("Dondo (凱莎): 今天天氣很好".to_string(), String::new());
        d.new_lines(&[shown.clone()], 0.0);
        // Chat opened: history above the known line, and a new ping below it.
        let c = game1();
        let ping = "坑友神人 (札克): 犽宿 閃現";
        let mut frame: Vec<(String, String)> = (0..6)
            .map(|i| (format!("玩家{i} (凱莎): 舊的訊息 {i}{i}{i}{i}"), String::new()))
            .collect();
        frame.push(shown);
        frame.push((ping.to_string(), ping_key(&parse_line(ping, &c))));
        let got = d.new_lines(&frame, 1.0);
        assert_eq!(got.iter().map(|f| f.index).collect::<Vec<_>>(), vec![7]);
    }

    #[test]
    fn dedupe_history_burst() {
        let mut d = ChatDedupe::default();
        d.new_lines(&[("一些舊訊息".to_string(), String::new())], 0.0);
        let burst: Vec<(String, String)> = (0..8)
            .map(|i| (format!("玩家{i} (凱莎): 訊息內容 {i}{i}{i}"), String::new()))
            .collect();
        assert!(d.new_lines(&burst, 1.0).is_empty());
    }
}
