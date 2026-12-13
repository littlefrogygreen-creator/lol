//! Enemy scouting: once a game has started (loading screen), look up the five enemies
//! through the League client – rank, recent games, KDA, wins and a 0–10 score – and use
//! their own rune history to tell whether they run Cosmic Insight (flash cooldown).

use crate::helper::SharedState;
use helper_core::live::ChampionTable;
use helper_core::scout::{aggregate, cosmic_hint, parse_match_history, Aggregate, MatchSummary};
use serde::Serialize;
use serde_json::Value;
use tauri::{AppHandle, Emitter};

#[derive(Debug, Clone, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct RankInfo {
    pub tier: String,
    pub division: String,
    pub lp: i64,
    pub wins: i64,
    pub losses: i64,
}

#[derive(Debug, Clone, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct ScoutPlayer {
    pub riot_id: String,
    pub champion_id: i64,
    pub position: String,
    pub rank: Option<RankInfo>,
    /// Match history not available (private, error or not found).
    pub hidden: bool,
    /// Newest first, at most 10.
    pub recent: Vec<MatchSummary>,
    pub total: Aggregate,
    /// Games on the champion they are playing now (within the fetched history).
    pub on_champ: Aggregate,
    pub cosmic: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct ScoutState {
    pub generation: u64,
    pub loading: bool,
    pub players: Vec<ScoutPlayer>,
    pub error: Option<String>,
    /** OP.GG region slug ("tw", "kr", "euw" …), empty if unknown. */
    pub region: String,
}

/// Riot platform id ("TW2", "EUW1" …) → OP.GG region slug.
fn opgg_region(platform: &str) -> String {
    let p = platform.to_uppercase();
    let table = [
        ("TW", "tw"), ("KR", "kr"), ("JP", "jp"), ("EUW", "euw"), ("EUN", "eune"), ("NA", "na"),
        ("BR", "br"), ("LA1", "lan"), ("LA2", "las"), ("OC", "oce"), ("TR", "tr"), ("RU", "ru"),
        ("SG", "sg"), ("PH", "ph"), ("TH", "th"), ("VN", "vn"), ("ME", "me"),
    ];
    table.iter().find(|(k, _)| p.starts_with(k)).map(|(_, v)| v.to_string()).unwrap_or_default()
}

/// Ranked solo/duo and ranked flex.
const RANKED_QUEUES: [i64; 2] = [420, 440];

fn s(v: &Value, k: &str) -> String {
    v.get(k).and_then(|x| x.as_str()).unwrap_or_default().to_string()
}

fn enc(x: &str) -> String {
    x.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => (b as char).to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}

/// The enemy team from `/lol-gameflow/v1/session`.
fn enemy_entries(session: &Value, my_puuid: &str) -> Vec<Value> {
    let gd = session.get("gameData").cloned().unwrap_or_default();
    let team = |k: &str| gd.get(k).and_then(|t| t.as_array()).cloned().unwrap_or_default();
    let (one, two) = (team("teamOne"), team("teamTwo"));
    let mine = |t: &[Value]| t.iter().any(|p| !my_puuid.is_empty() && s(p, "puuid") == my_puuid);
    if mine(&one) {
        two
    } else if mine(&two) {
        one
    } else {
        two
    }
}

async fn lookup_puuid(shared: &SharedState, riot_id: &str) -> Option<String> {
    let (name, tag) = riot_id.split_once('#')?;
    let v = shared
        .lcu
        .get(&format!("lol-summoner/v1/alias/lookup?gameName={}&tagLine={}", enc(name), enc(tag)))
        .await
        .ok()?;
    let p = s(&v, "puuid");
    (!p.is_empty()).then_some(p)
}

async fn scout_one(shared: SharedState, puuid: String, mut riot_id: String, champion_id: i64, position: String) -> ScoutPlayer {
    let mut out = ScoutPlayer { riot_id: riot_id.clone(), champion_id, position, ..Default::default() };
    let puuid = if puuid.is_empty() {
        match lookup_puuid(&shared, &riot_id).await {
            Some(p) => p,
            None => {
                out.hidden = true;
                return out;
            }
        }
    } else {
        puuid
    };
    if riot_id.is_empty() {
        if let Ok(v) = shared.lcu.get(&format!("lol-summoner/v1/summoners/by-puuid/{puuid}")).await {
            let (n, t) = (s(&v, "gameName"), s(&v, "tagLine"));
            riot_id = if t.is_empty() { n } else { format!("{n}#{t}") };
            out.riot_id = riot_id;
        }
    }
    if let Ok(v) = shared.lcu.get(&format!("lol-ranked/v1/ranked-stats/{puuid}")).await {
        if let Some(q) = v.get("queueMap").and_then(|m| m.get("RANKED_SOLO_5x5")) {
            let tier = s(q, "tier");
            if !tier.is_empty() && tier != "NONE" {
                out.rank = Some(RankInfo {
                    tier,
                    division: s(q, "division"),
                    lp: q.get("leaguePoints").and_then(|x| x.as_i64()).unwrap_or(0),
                    wins: q.get("wins").and_then(|x| x.as_i64()).unwrap_or(0),
                    losses: q.get("losses").and_then(|x| x.as_i64()).unwrap_or(0),
                });
            }
        }
    }
    // Up to 50 games; some clients refuse that many, then fall back to 20.
    let mut history = shared
        .lcu
        .get(&format!("lol-match-history/v1/products/lol/{puuid}/matches?begIndex=0&endIndex=49"))
        .await;
    if history.is_err() {
        history = shared
            .lcu
            .get(&format!("lol-match-history/v1/products/lol/{puuid}/matches?begIndex=0&endIndex=19"))
            .await;
    }
    match history {
        Ok(v) => {
            let mut ms = parse_match_history(&v, &puuid);
            ms.sort_by(|a, b| b.created.cmp(&a.created));
            if ms.is_empty() {
                out.hidden = true;
            }
            // Runes: any mode tells us about Cosmic Insight.
            out.cosmic = cosmic_hint(&ms, champion_id);
            // Performance: ranked games only (solo/duo 420, flex 440).
            ms.retain(|m| RANKED_QUEUES.contains(&m.queue_id));
            ms.truncate(10);
            out.total = aggregate(&ms);
            out.on_champ = aggregate(ms.iter().filter(|m| m.champion_id == champion_id));
            out.recent = ms;
        }
        Err(_) => out.hidden = true,
    }
    out
}

/// Look up the current game's enemies (spawned once per game).
pub async fn run(app: AppHandle, shared: SharedState, generation: u64, my_puuid: String, champs: ChampionTable) {
    *shared.scout.lock().unwrap() = ScoutState { generation, loading: true, ..Default::default() };
    let _ = app.emit("helper:scout", generation);
    let region = shared
        .lcu
        .get("riotclient/region-locale")
        .await
        .ok()
        .and_then(|v| v.get("region").and_then(|r| r.as_str()).map(opgg_region))
        .unwrap_or_default();
    let session = shared.lcu.get("lol-gameflow/v1/session").await.unwrap_or_default();
    let mut entries: Vec<(String, String, i64, String)> = enemy_entries(&session, &my_puuid)
        .iter()
        .map(|p| {
            let name = {
                let (g, t) = (s(p, "gameName"), s(p, "tagLine"));
                if !g.is_empty() && !t.is_empty() {
                    format!("{g}#{t}")
                } else {
                    s(p, "summonerName")
                }
            };
            let cid = p.get("championId").and_then(|x| x.as_i64()).unwrap_or(0);
            (s(p, "puuid"), name, cid, s(p, "selectedPosition").to_uppercase())
        })
        .filter(|(puuid, name, _, _)| !puuid.is_empty() || name.contains('#'))
        .collect();
    // Started the app mid-game: take names from the Live Client data instead.
    if entries.is_empty() {
        let enemies = shared.tracker.lock().unwrap().snapshot(shared.now()).enemies;
        let riot_ids = shared.tracker.lock().unwrap().enemy_riot_ids();
        for (e, rid) in enemies.iter().zip(riot_ids) {
            let cid = champs.iter().find(|(_, (alias, _))| *alias == e.champion_id).map(|(id, _)| *id).unwrap_or(0);
            entries.push((String::new(), rid, cid, e.position.clone()));
        }
    }
    let tasks: Vec<_> = entries
        .into_iter()
        .map(|(puuid, name, cid, pos)| tauri::async_runtime::spawn(scout_one(shared.clone(), puuid, name, cid, pos)))
        .collect();
    let mut players = Vec::new();
    for t in tasks {
        if let Ok(p) = t.await {
            players.push(p);
        }
    }
    // Feed Cosmic Insight hints to the flash timers.
    {
        let mut tr = shared.tracker.lock().unwrap();
        for p in &players {
            if let (Some(h), Some((alias, _))) = (p.cosmic, champs.get(&p.champion_id)) {
                tr.set_cosmic_hint(alias, h);
            }
        }
    }
    let mut st = shared.scout.lock().unwrap();
    if st.generation == generation {
        st.loading = false;
        st.error = if players.is_empty() { Some("讀不到敵方玩家".into()) } else { None };
        st.players = players;
        st.region = region;
    }
    drop(st);
    let _ = app.emit("helper:scout", generation);
}
