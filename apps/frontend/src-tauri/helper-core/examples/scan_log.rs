//! Replays the OCR lines from an old LoLHelper log through the parser.
use helper_core::chat::{parse_line, Candidate};
use std::collections::BTreeMap;
fn main() {
    let path = std::env::args().nth(1).expect("log path");
    let log = std::fs::read_to_string(path).unwrap();
    let mut enemies: Vec<String> = vec![];
    let allies = ["凱莎", "歐拉夫", "莉安娜", "卡蜜兒", "札克", "依瑞莉雅"];
    let mut hits: BTreeMap<String, usize> = BTreeMap::new();
    for l in log.lines() {
        if let Some(i) = l.find("Match started (CLASSIC): ") {
            enemies = l[i + 25..].split(", ").map(|s| s.split(':').nth(1).unwrap().to_string()).collect();
            println!("== match {:?}", enemies);
        }
        let Some(i) = l.find("lines=[") else { continue };
        let cands: Vec<Candidate> = enemies.iter().enumerate()
            .map(|(i, n)| Candidate { index: i, is_enemy: true, names: vec![n.clone()] })
            .chain(allies.iter().map(|n| Candidate { index: 0, is_enemy: false, names: vec![n.to_string()] }))
            .collect();
        for part in l[i + 7..].split("\" \"") {
            let t = part.trim_matches(|c| c == '"' || c == ']');
            if let Some(p) = parse_line(t, &cands) {
                *hits.entry(format!("{} <- {}", enemies[p.enemy_index], helper_core::text::normalize(t))).or_default() += 1;
            }
        }
    }
    for (k, v) in hits { println!("{v:4} {k}"); }
}
