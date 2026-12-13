//! ARAM Mayhem: recognise the augment cards on screen from OCR'd lines.
//!
//! Card titles are matched against every augment name (`augment-names.json`, from
//! CommunityDragon) and rated with the tier list (`mayhem-augments.json`). Cards
//! the tier list has not rated yet are still found, with an empty tier.

use crate::text::{latin_only, normalize_name, similarity};
use serde::{Deserialize, Serialize};
use std::sync::OnceLock;

const DATA: &str = include_str!("../../../src/helper/data/mayhem-augments.json");
const NAMES: &str = include_str!("../../../src/helper/data/augment-names.json");

#[derive(Debug, Clone, Deserialize)]
pub struct Augment {
    pub id: Option<i64>,
    pub en: String,
    pub zh: String,
    pub tier: String,
    #[serde(default)]
    pub rarity: String,
}

#[derive(Deserialize)]
struct Data {
    augments: Vec<Augment>,
}

#[derive(Deserialize)]
struct Name {
    id: i64,
    en: String,
    zh: String,
    #[serde(default)]
    rarity: String,
}

#[derive(Deserialize)]
struct Names {
    augments: Vec<Name>,
}

struct Entry {
    aug: Augment,
    zh: String,
    en: String,
}

fn entries() -> &'static [Entry] {
    static LIST: OnceLock<Vec<Entry>> = OnceLock::new();
    LIST.get_or_init(|| {
        let data: Data = serde_json::from_str(DATA).expect("bundled tier list");
        let mut list: Vec<Entry> = data
            .augments
            .into_iter()
            .filter(|a| a.id.is_some())
            .map(|a| Entry { zh: normalize_name(&a.zh), en: latin_only(&normalize_name(&a.en)), aug: a })
            .collect();
        // Every other augment, unrated. Same name twice (Arena and Mayhem copies): keep the
        // newer, higher id.
        let mut names: Names = serde_json::from_str(NAMES).expect("bundled augment names");
        names.augments.sort_by(|a, b| b.id.cmp(&a.id));
        for n in names.augments {
            let zh = normalize_name(&n.zh);
            let en = latin_only(&normalize_name(&n.en));
            if zh.chars().count() < 2 || list.iter().any(|e| e.zh == zh || (!en.is_empty() && e.en == en)) {
                continue;
            }
            let aug = Augment { id: Some(n.id), en: n.en, zh: n.zh, tier: String::new(), rarity: n.rarity };
            list.push(Entry { aug, zh, en });
        }
        list
    })
}

/// Game modes with augment picks (ARAM Mayhem reports "KIWI"; some builds say "ARAM").
pub fn mode_has_augments(mode: &str) -> bool {
    let m = mode.to_ascii_uppercase();
    m == "KIWI" || m.contains("ARAM") || m.contains("MAYHEM")
}

pub fn by_id(id: i64) -> Option<&'static Augment> {
    entries().iter().map(|e| &e.aug).find(|a| a.id == Some(id))
}

pub fn count() -> usize {
    entries().len()
}

/// One OCR'd line with its bounding box (pixels of the scanned image).
#[derive(Debug, Clone, PartialEq)]
pub struct TextBox {
    pub text: String,
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

/// A recognised card. Coordinates are fractions (0–1) of the scanned image.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AugmentHit {
    pub id: i64,
    pub name: String,
    pub tier: String,
    pub rarity: String,
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
    pub score: f64,
}

/// Best augment for one line, with its similarity.
fn best_match(text: &str) -> Option<(&'static Entry, f64)> {
    let norm = normalize_name(text);
    let latin = latin_only(&norm);
    let cjk = norm.chars().count() > latin.chars().count();
    let mut best: Option<(&Entry, f64)> = None;
    for e in entries() {
        let (a, b) = if cjk { (norm.as_str(), e.zh.as_str()) } else { (latin.as_str(), e.en.as_str()) };
        let len = b.chars().count();
        if len < 2 || a.is_empty() {
            continue;
        }
        // Titles are short: a line much longer than the name is a description, not a title.
        let alen = a.chars().count();
        if alen > len * 2 + 2 || alen * 2 + 1 < len {
            continue;
        }
        let s = similarity(a, b);
        if best.map_or(true, |(_, bs)| s > bs) {
            best = Some((e, s));
        }
    }
    best
}

/// Needed similarity: short names must be read almost exactly.
fn threshold(name_len: usize) -> f64 {
    match name_len {
        0..=2 => 0.99,
        3..=4 => 0.74,
        _ => 0.7,
    }
}

/// Finds the augment cards among OCR'd lines of an image `width`×`height`.
/// Needs at least two cards side by side, so stray matches elsewhere on screen are ignored.
pub fn match_cards(lines: &[TextBox], width: f64, height: f64) -> Vec<AugmentHit> {
    let mut hits: Vec<AugmentHit> = Vec::new();
    for l in lines {
        let Some((e, score)) = best_match(&l.text) else { continue };
        let len = e.zh.chars().count().min(if e.en.is_empty() { usize::MAX } else { e.en.chars().count() });
        if score < threshold(len) {
            continue;
        }
        let hit = AugmentHit {
            id: e.aug.id.unwrap_or_default(),
            name: e.aug.zh.clone(),
            tier: e.aug.tier.clone(),
            rarity: e.aug.rarity.clone(),
            x: l.x / width,
            y: l.y / height,
            w: l.w / width,
            h: l.h / height,
            score,
        };
        match hits.iter_mut().find(|h| h.id == hit.id) {
            Some(h) if h.score < hit.score => *h = hit,
            Some(_) => {}
            None => hits.push(hit),
        }
    }
    // Cards share a row: keep the largest group of hits whose centres line up vertically.
    let cy = |h: &AugmentHit| h.y + h.h / 2.0;
    let mut best: Vec<AugmentHit> = Vec::new();
    for anchor in &hits {
        let row: Vec<AugmentHit> = hits.iter().filter(|h| (cy(h) - cy(anchor)).abs() < 0.06).cloned().collect();
        if row.len() > best.len() {
            best = row;
        }
    }
    // Card titles are big text; names in other tools' side panels are much smaller.
    let tallest = best.iter().map(|h| h.h).fold(0.0, f64::max);
    best.retain(|h| h.h >= tallest * 0.6);
    // Side by side, not stacked text of a single card.
    best.sort_by(|a, b| a.x.partial_cmp(&b.x).unwrap());
    best.dedup_by(|b, a| (b.x + b.w / 2.0 - (a.x + a.w / 2.0)).abs() < 0.08);
    if best.len() < 2 {
        return Vec::new();
    }
    best.truncate(4);
    best
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(text: &str, x: f64, y: f64) -> TextBox {
        TextBox { text: text.into(), x, y, w: 180.0, h: 30.0 }
    }

    #[test]
    fn loads_bundled_list() {
        assert!(count() > 100);
    }

    #[test]
    fn three_cards_with_ocr_noise() {
        // Windows OCR puts spaces between CJK characters and mixes in description lines.
        let lines = vec![
            line("命 定 武 器", 300.0, 400.0),
            line("蜜 蜂 來 襲 ! ! !", 860.0, 402.0),
            line("轟鳴低音", 1420.0, 399.0),
            line("你的普攻會對附近敵人造成額外魔法傷害，並且", 280.0, 520.0),
            line("12", 900.0, 900.0),
        ];
        let hits = match_cards(&lines, 1920.0, 1080.0);
        let ids: Vec<i64> = hits.iter().map(|h| h.id).collect();
        assert_eq!(ids, vec![3081, 3086, 3078]);
        assert!(hits.iter().all(|h| !h.tier.is_empty()));
        assert!((hits[0].x - 300.0 / 1920.0).abs() < 1e-9);
    }

    #[test]
    fn one_wrong_character_still_matches() {
        let lines = vec![line("命定武噐", 300.0, 400.0), line("轟鳴低音", 1420.0, 400.0)];
        assert_eq!(match_cards(&lines, 1920.0, 1080.0).len(), 2);
    }

    #[test]
    fn english_client() {
        let lines = vec![line("Weapon of Destiny", 300.0, 400.0), line("BEES!!!", 860.0, 400.0)];
        let ids: Vec<i64> = match_cards(&lines, 1920.0, 1080.0).iter().map(|h| h.id).collect();
        assert_eq!(ids, vec![3081, 3086]);
    }

    #[test]
    fn single_or_unrelated_text_is_ignored() {
        assert!(match_cards(&[line("命定武器", 300.0, 400.0)], 1920.0, 1080.0).is_empty());
        let chat = vec![line("[全部] 某某某: 閃現 3:20", 20.0, 800.0), line("凱特琳 擊殺了 犽宿", 900.0, 100.0)];
        assert!(match_cards(&chat, 1920.0, 1080.0).is_empty());
    }

    #[test]
    fn small_text_beside_the_cards_is_ignored() {
        // Layout from a 1920x1080 screenshot: three titles at y≈480, plus another
        // tool's list on the right whose entry happens to sit on the same row.
        let mut lines = vec![
            line("Clown College", 360.0, 480.0),
            line("Ultimate Awakening", 860.0, 482.0),
            line("Snowball Roulette", 1370.0, 481.0),
        ];
        lines.push(TextBox { text: "Infinite Recursion".into(), x: 1650.0, y: 486.0, w: 120.0, h: 14.0 });
        let hits = match_cards(&lines, 1920.0, 1080.0);
        let ids: Vec<i64> = hits.iter().map(|h| h.id).collect();
        assert_eq!(ids, vec![1310, 1349, 1342]);
        // Snowball Roulette is not in the tier list yet: found, but unrated.
        assert_eq!(hits[2].tier, "");
        assert_eq!(hits[2].name, "雪球輪盤");
    }

    #[test]
    fn titles_on_different_rows_do_not_pair() {
        let lines = vec![line("命定武器", 300.0, 100.0), line("轟鳴低音", 1420.0, 700.0)];
        assert!(match_cards(&lines, 1920.0, 1080.0).is_empty());
    }
}
