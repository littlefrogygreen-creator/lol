//! Rune suggestions backed by the League client:
//! - the client's own recommended pages,
//! - pages the server's top-ranked players used on the champion (collected slowly in
//!   the background from their match history and cached on disk),
//! - applying a page to the client.

use crate::helper::SharedState;
use helper_core::runes::{HighEloStore, PageStat};
use helper_core::scout::{parse_match_history, RunePage};
use serde::Serialize;
use serde_json::{json, Value};
use std::path::PathBuf;
use std::time::Duration;

#[derive(Debug, Clone, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct HighEloState {
    #[serde(skip)]
    pub store: HighEloStore,
    #[serde(skip)]
    pub loaded: bool,
    pub crawling: bool,
    pub players_done: usize,
    pub players_total: usize,
    pub samples: usize,
    pub updated_at: i64,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct RuneContext {
    pub in_champ_select: bool,
    pub champion_id: i64,
    pub position: String,
    pub map_id: i64,
    pub queue_id: i64,
    pub allies: Vec<i64>,
    pub enemies: Vec<i64>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HighEloResult {
    pub pages: Vec<PageStat>,
    pub champion_games: usize,
    pub state: HighEloState,
}

const REFRESH_SECS: i64 = 20 * 3600;
const MAX_PLAYERS: usize = 220;
const KEEP_DAYS: i64 = 21;

fn store_path(shared: &SharedState) -> PathBuf {
    shared
        .config_path
        .parent()
        .map(|p| p.join("highelo-runes.json"))
        .unwrap_or_else(|| PathBuf::from("highelo-runes.json"))
}

fn now_secs() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

fn ensure_loaded(shared: &SharedState) {
    let mut st = shared.highelo.lock().unwrap();
    if st.loaded {
        return;
    }
    st.loaded = true;
    if let Ok(text) = std::fs::read_to_string(store_path(shared)) {
        if let Ok(store) = serde_json::from_str::<HighEloStore>(&text) {
            st.store = store;
        }
    }
    st.samples = st.store.samples.len();
    st.updated_at = st.store.updated_at;
    st.players_done = st.store.done.len();
}

fn save(shared: &SharedState) {
    let text = {
        let st = shared.highelo.lock().unwrap();
        serde_json::to_string(&st.store).unwrap_or_default()
    };
    let path = store_path(shared);
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let _ = std::fs::write(path, text);
}

fn idle_phase(phase: &str) -> bool {
    matches!(phase, "None" | "Lobby" | "Matchmaking" | "EndOfGame" | "PreEndOfGame" | "WaitingForStats")
}

/// Every object with a "puuid" anywhere in `v`, with its league points if present.
fn collect_puuids(v: &Value, out: &mut Vec<(String, i64)>) {
    match v {
        Value::Object(m) => {
            if let Some(p) = m.get("puuid").and_then(|x| x.as_str()) {
                if !p.is_empty() {
                    let lp = m.get("leaguePoints").and_then(|x| x.as_i64()).unwrap_or(0);
                    out.push((p.to_string(), lp));
                }
            }
            for x in m.values() {
                collect_puuids(x, out);
            }
        }
        Value::Array(a) => a.iter().for_each(|x| collect_puuids(x, out)),
        _ => {}
    }
}

/// Background crawler: while the client is idle, read the ranked games of the server's
/// Challenger / Grandmaster players (one player every ~1.5 s) and keep their rune pages.
pub async fn crawler_loop(shared: SharedState) {
    tokio::time::sleep(Duration::from_secs(20)).await;
    let mut ladder: Vec<String> = Vec::new();
    loop {
        tokio::time::sleep(Duration::from_secs(15)).await;
        if !shared.cfg().collect_highelo {
            continue;
        }
        let phase = shared.status.lock().unwrap().phase.clone();
        if !idle_phase(&phase) {
            continue;
        }
        ensure_loaded(&shared);
        let (fresh, done) = {
            let st = shared.highelo.lock().unwrap();
            (now_secs() - st.store.updated_at < REFRESH_SECS, st.store.done.clone())
        };
        if fresh {
            continue;
        }
        if ladder.is_empty() {
            let mut found = Vec::new();
            for tier in ["CHALLENGER", "GRANDMASTER"] {
                match shared.lcu.get(&format!("lol-ranked/v1/apex-leagues/RANKED_SOLO_5x5/{tier}")).await {
                    Ok(v) => collect_puuids(&v, &mut found),
                    Err(e) => shared.highelo.lock().unwrap().error = Some(e),
                }
            }
            found.sort_by(|a, b| b.1.cmp(&a.1));
            let mut seen = std::collections::HashSet::new();
            ladder = found.into_iter().map(|(p, _)| p).filter(|p| seen.insert(p.clone())).take(MAX_PLAYERS).collect();
            if ladder.is_empty() {
                continue;
            }
        }
        let todo: Vec<String> = ladder.iter().filter(|p| !done.contains(p)).cloned().collect();
        {
            let mut st = shared.highelo.lock().unwrap();
            st.crawling = true;
            st.players_total = ladder.len();
            st.error = None;
        }
        let mut since_save = 0;
        for puuid in todo {
            let phase = shared.status.lock().unwrap().phase.clone();
            if !idle_phase(&phase) || !shared.cfg().collect_highelo {
                break; // champ select or game: pause, continue later
            }
            if let Ok(v) = shared
                .lcu
                .get(&format!("lol-match-history/v1/products/lol/{puuid}/matches?begIndex=0&endIndex=19"))
                .await
            {
                let games = parse_match_history(&v, &puuid);
                let mut st = shared.highelo.lock().unwrap();
                st.store.add_games(&games);
                st.store.done.push(puuid);
                st.players_done = st.store.done.len();
                st.samples = st.store.samples.len();
            }
            since_save += 1;
            if since_save >= 10 {
                since_save = 0;
                save(&shared);
            }
            tokio::time::sleep(Duration::from_millis(1500)).await;
        }
        let finished = {
            let mut st = shared.highelo.lock().unwrap();
            st.crawling = false;
            let finished = ladder.iter().all(|p| st.store.done.contains(p));
            if finished {
                st.store.updated_at = now_secs();
                st.store.done.clear();
                st.store.prune(now_secs() * 1000, KEEP_DAYS);
                st.updated_at = st.store.updated_at;
                st.samples = st.store.samples.len();
            }
            finished
        };
        if finished {
            ladder.clear();
        }
        save(&shared);
    }
}

pub fn highelo_pages(shared: &SharedState, champion_id: i64, position: &str) -> HighEloResult {
    ensure_loaded(shared);
    let st = shared.highelo.lock().unwrap();
    HighEloResult {
        pages: st.store.top_pages(champion_id, &position.to_uppercase(), 2),
        champion_games: st.store.count(champion_id),
        state: st.clone(),
    }
}

/// What the player is about to play (champ select), for the rune page.
pub async fn context(shared: &SharedState) -> RuneContext {
    let mut c = RuneContext::default();
    if let Ok(flow) = shared.lcu.get("lol-gameflow/v1/session").await {
        c.map_id = flow.get("map").and_then(|m| m.get("id")).and_then(|x| x.as_i64()).unwrap_or(0);
        c.queue_id = flow
            .get("gameData")
            .and_then(|g| g.get("queue"))
            .and_then(|q| q.get("id"))
            .and_then(|x| x.as_i64())
            .unwrap_or(0);
    }
    let Ok(cs) = shared.lcu.get("lol-champ-select/v1/session").await else { return c };
    if cs.is_null() {
        return c;
    }
    c.in_champ_select = true;
    let me = cs.get("localPlayerCellId").and_then(|x| x.as_i64()).unwrap_or(-1);
    let champ = |p: &Value| {
        let id = p.get("championId").and_then(|x| x.as_i64()).unwrap_or(0);
        if id > 0 {
            id
        } else {
            p.get("championPickIntent").and_then(|x| x.as_i64()).unwrap_or(0)
        }
    };
    for p in cs.get("myTeam").and_then(|t| t.as_array()).into_iter().flatten() {
        let id = champ(p);
        if p.get("cellId").and_then(|x| x.as_i64()) == Some(me) {
            c.champion_id = id;
            c.position = p.get("assignedPosition").and_then(|x| x.as_str()).unwrap_or_default().to_uppercase();
        } else if id > 0 {
            c.allies.push(id);
        }
    }
    for p in cs.get("theirTeam").and_then(|t| t.as_array()).into_iter().flatten() {
        let id = p.get("championId").and_then(|x| x.as_i64()).unwrap_or(0);
        if id > 0 {
            c.enemies.push(id);
        }
    }
    c
}

/// The client's recommended pages for a champion.
pub async fn recommended(shared: &SharedState, champion_id: i64, position: &str, map_id: i64) -> Vec<RunePage> {
    let map = if map_id > 0 { map_id } else { 11 };
    let pos = if position.is_empty() { "NONE".to_string() } else { position.to_uppercase() };
    let mut pages = Vec::new();
    for p in [pos.clone(), pos.to_lowercase(), "NONE".into()] {
        let path = format!("lol-perks/v1/recommended-pages/champion/{champion_id}/position/{p}/map/{map}");
        if let Ok(Value::Array(arr)) = shared.lcu.get(&path).await {
            for r in arr {
                let ids: Vec<i64> = r
                    .get("perks")
                    .and_then(|x| x.as_array())
                    .map(|a| a.iter().filter_map(|p| p.get("id").and_then(|x| x.as_i64()).or(p.as_i64())).collect())
                    .unwrap_or_default();
                let page = RunePage {
                    primary: r.get("primaryPerkStyleId").and_then(|x| x.as_i64()).unwrap_or(0),
                    sub: r.get("secondaryPerkStyleId").and_then(|x| x.as_i64()).unwrap_or(0),
                    perks: ids.iter().take(6).copied().collect(),
                    shards: ids.iter().skip(6).take(3).copied().collect(),
                };
                if page.is_complete() && !pages.contains(&page) {
                    pages.push(page);
                }
            }
            if !pages.is_empty() {
                break;
            }
        }
    }
    pages
}

/// Put a page into the client and make it current. Reuses the page this app made
/// before; otherwise adds one, or overwrites the current editable page when full.
pub async fn apply(shared: &SharedState, name: &str, page: &RunePage) -> Result<(), String> {
    if !page.is_complete() || page.shards.len() != 3 {
        return Err("符文頁不完整".into());
    }
    let mut ids = page.perks.clone();
    ids.extend(&page.shards);
    let body = json!({
        "name": name,
        "primaryStyleId": page.primary,
        "subStyleId": page.sub,
        "selectedPerkIds": ids,
        "current": true,
    });
    let pages = shared.lcu.get("lol-perks/v1/pages").await?;
    let pages = pages.as_array().cloned().unwrap_or_default();
    let editable = |p: &Value| p.get("isEditable").and_then(|x| x.as_bool()).unwrap_or(false);
    let id_of = |p: &Value| p.get("id").and_then(|x| x.as_i64()).unwrap_or(0);
    let ours = pages.iter().find(|p| {
        editable(p) && p.get("name").and_then(|x| x.as_str()).map(|n| n.starts_with("LH ")).unwrap_or(false)
    });
    if let Some(p) = ours {
        // Replace our earlier page.
        let _ = shared.lcu.delete(&format!("lol-perks/v1/pages/{}", id_of(p))).await;
    }
    match shared.lcu.post_json("lol-perks/v1/pages", &body).await {
        Ok(_) => Ok(()),
        Err(first) => {
            // No free page: overwrite the current page if it can be edited.
            let current = pages.iter().find(|p| p.get("current").and_then(|x| x.as_bool()).unwrap_or(false) && editable(p));
            match current {
                Some(c) => {
                    shared.lcu.put_json(&format!("lol-perks/v1/pages/{}", id_of(c)), &body).await?;
                    Ok(())
                }
                None => Err(format!("符文頁已滿，請先在客戶端刪掉一頁（{first}）")),
            }
        }
    }
}
