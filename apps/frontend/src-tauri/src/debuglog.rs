//! Chat-reading debug log: what the OCR read, how each line was understood and what
//! the timer did with it, plus pictures of the chat whenever a flash message is on
//! screen. Lets a user send in exactly what went wrong.
#![cfg_attr(not(windows), allow(dead_code))]

use crate::helper::LineReport;
use helper_core::image::Bgra;
use std::io::Write;
use std::path::PathBuf;

pub struct Pass<'a> {
    pub game_time: f64,
    pub capture: &'static str,
    pub ocr_ms: u64,
    /// From screenshot to timer update.
    pub delay_ms: u64,
    pub region: (i32, i32),
    pub lines: &'a [LineReport],
    pub crop: &'a Bgra,
    pub ocr_input: &'a Bgra,
}

pub struct DebugLog {
    dir: PathBuf,
    last_lines: Vec<String>,
    images: u32,
}

const MAX_LOG_BYTES: u64 = 4 * 1024 * 1024;
const MAX_IMAGES: usize = 60;

fn looks_like_flash(s: &str) -> bool {
    let l = s.to_lowercase();
    s.contains('閃') || s.contains('現') || s.contains('閁') || l.contains("flash")
}

fn mmss(t: f64) -> String {
    let s = t.max(0.0) as i64;
    format!("{}:{:02}", s / 60, s % 60)
}

impl DebugLog {
    pub fn new(dir: PathBuf) -> Self {
        Self { dir, last_lines: Vec::new(), images: 0 }
    }

    /// Write a pass to the log if it is worth looking at: a line that mentions flash,
    /// was understood as a ping, or was new. Unchanged screens are not repeated.
    pub fn record(&mut self, p: &Pass) {
        let interesting = p.lines.iter().any(|l| {
            l.parsed.is_some() || l.outcome.is_some() || (l.fresh_ago.is_some() && looks_like_flash(&l.raw))
        });
        let texts: Vec<String> = p.lines.iter().map(|l| l.raw.clone()).collect();
        if !interesting || texts == self.last_lines {
            return;
        }
        self.last_lines = texts;
        if std::fs::create_dir_all(&self.dir).is_err() {
            return;
        }
        let path = self.dir.join("chat-log.txt");
        if std::fs::metadata(&path).map(|m| m.len() > MAX_LOG_BYTES).unwrap_or(false) {
            let _ = std::fs::rename(&path, self.dir.join("chat-log.old.txt"));
        }
        let wall = chrono_like_now();
        let mut out = format!(
            "\n[{wall}] 遊戲 {} | 擷取 {} | 範圍 {}x{} | OCR {}ms | 擷取到更新 {}ms\n",
            mmss(p.game_time),
            p.capture,
            p.region.0,
            p.region.1,
            p.ocr_ms,
            p.delay_ms
        );
        let new_flash = p.lines.iter().any(|l| l.fresh_ago.is_some() && looks_like_flash(&l.raw));
        let mut image = String::new();
        if new_flash {
            self.images += 1;
            let name = format!("{}-{:04}", mmss(p.game_time).replace(':', "m"), self.images);
            let ok_raw = crate::helper::png_bytes(p.crop)
                .ok()
                .and_then(|b| std::fs::write(self.dir.join(format!("{name}-chat.png")), b).ok());
            let ok_pre = crate::helper::png_bytes(p.ocr_input)
                .ok()
                .and_then(|b| std::fs::write(self.dir.join(format!("{name}-ocr.png")), b).ok());
            if ok_raw.is_some() || ok_pre.is_some() {
                image = name;
                self.prune_images();
            }
        }
        if !image.is_empty() {
            out.push_str(&format!("  圖片: {image}-chat.png / {image}-ocr.png\n"));
        }
        for l in p.lines {
            let mut tags = Vec::new();
            if let Some(a) = l.fresh_ago {
                tags.push(format!("新訊息 {:.1}s 前出現", a));
            }
            if let Some(x) = &l.parsed {
                tags.push(format!("→ {x}"));
            } else if looks_like_flash(&l.raw) {
                tags.push("→ 看不懂是誰".into());
            }
            if let Some(o) = l.outcome {
                tags.push(o.to_string());
            }
            out.push_str(&format!("  「{}」 {}\n", l.raw, tags.join(" | ")));
        }
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&path) {
            let _ = f.write_all(out.as_bytes());
        }
    }

    /// A line at the start of every game: who the enemies are.
    pub fn game_started(&mut self, enemies: &[String]) {
        if std::fs::create_dir_all(&self.dir).is_err() {
            return;
        }
        self.last_lines.clear();
        let path = self.dir.join("chat-log.txt");
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&path) {
            let _ = writeln!(
                f,
                "\n==== [{}] 新的一場 · 版本 {} · 敵方：{} ====",
                chrono_like_now(),
                env!("CARGO_PKG_VERSION"),
                enemies.join("、")
            );
        }
    }

    fn prune_images(&self) {
        let Ok(rd) = std::fs::read_dir(&self.dir) else { return };
        let mut files: Vec<(std::time::SystemTime, PathBuf)> = rd
            .filter_map(|e| e.ok())
            .map(|e| e.path())
            .filter(|p| p.extension().map(|x| x == "png").unwrap_or(false))
            .filter_map(|p| std::fs::metadata(&p).and_then(|m| m.modified()).ok().map(|t| (t, p)))
            .collect();
        if files.len() <= MAX_IMAGES {
            return;
        }
        files.sort();
        for (_, p) in files.iter().take(files.len() - MAX_IMAGES) {
            let _ = std::fs::remove_file(p);
        }
    }
}

/// Local wall-clock time as HH:MM:SS (no extra dependency; local offset via Windows).
fn chrono_like_now() -> String {
    #[cfg(windows)]
    unsafe {
        let t = windows::Win32::System::SystemInformation::GetLocalTime();
        return format!("{:02}:{:02}:{:02}", t.wHour, t.wMinute, t.wSecond);
    }
    #[allow(unreachable_code)]
    {
        let s = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        format!("{:02}:{:02}:{:02}", (s / 3600) % 24, (s / 60) % 60, s % 60)
    }
}
