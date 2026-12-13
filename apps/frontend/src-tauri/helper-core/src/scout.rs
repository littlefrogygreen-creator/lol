//! Enemy scouting: turn the League client's match-history JSON into a short summary
//! (recent champions, KDA, wins, a 0–10 performance score) and pull rune pages out of
//! it (used for the high-elo rune data and to guess an enemy's Cosmic Insight).

use serde::{Deserialize, Serialize};
use serde_json::Value;

pub const COSMIC_INSIGHT_PERK: i64 = 8347;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct RunePage {
    pub primary: i64,
    pub sub: i64,
    /// perk0..perk5 (keystone first).
    pub perks: Vec<i64>,
    /// statPerk0..2 (shards), may be empty when the client does not report them.
    pub shards: Vec<i64>,
}

impl RunePage {
    pub fn is_complete(&self) -> bool {
        self.primary > 0 && self.sub > 0 && self.perks.len() == 6 && self.perks.iter().all(|p| *p > 0)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct MatchSummary {
    pub game_id: i64,
    pub queue_id: i64,
    /// Unix milliseconds.
    pub created: i64,
    pub minutes: f64,
    pub champion_id: i64,
    pub win: bool,
    pub kills: i64,
    pub deaths: i64,
    pub assists: i64,
    pub cs: i64,
    pub damage: i64,
    pub gold: i64,
    pub vision: i64,
    /// "TOP" / "JUNGLE" / "MIDDLE" / "BOTTOM" / "UTILITY" / "" (best guess).
    pub position: String,
    pub game_version: String,
    pub runes: Option<RunePage>,
    /// 0..10
    pub score: f64,
}

fn i(v: &Value, k: &str) -> i64 {
    v.get(k).and_then(|x| x.as_i64().or_else(|| x.as_f64().map(|f| f as i64))).unwrap_or(0)
}

fn st(v: &Value, k: &str) -> String {
    v.get(k).and_then(|x| x.as_str()).unwrap_or_default().to_string()
}

fn position_of(timeline: &Value) -> String {
    let lane = st(timeline, "lane").to_uppercase();
    let role = st(timeline, "role").to_uppercase();
    match (lane.as_str(), role.as_str()) {
        ("TOP", _) => "TOP",
        ("JUNGLE", _) => "JUNGLE",
        ("MIDDLE" | "MID", _) => "MIDDLE",
        ("BOTTOM" | "BOT", "DUO_SUPPORT") => "UTILITY",
        ("BOTTOM" | "BOT", _) => "BOTTOM",
        _ => "",
    }
    .to_string()
}

/// A rough 0–10 rating of one game (our own, not any site's score): KDA, damage and
/// farm per minute, vision, and a little for the result.
pub fn score_game(m: &MatchSummary) -> f64 {
    let mins = m.minutes.max(5.0);
    let kda = (m.kills + m.assists) as f64 / (m.deaths.max(1)) as f64;
    let dpm = m.damage as f64 / mins;
    let cspm = m.cs as f64 / mins;
    let vpm = m.vision as f64 / mins;
    let support = m.position == "UTILITY";
    let mut s = 5.0;
    s += ((kda.min(8.0) - 2.5) / 2.0).clamp(-2.0, 2.2);
    s += ((dpm - 550.0) / 450.0).clamp(-1.0, 1.5);
    if support {
        s += ((vpm - 1.6) / 0.8).clamp(-0.6, 1.0);
    } else {
        s += ((cspm - 5.5) / 2.5).clamp(-0.8, 0.8);
    }
    s += if m.win { 0.6 } else { -0.4 };
    (s.clamp(0.0, 10.0) * 10.0).round() / 10.0
}

/// Parse `/lol-match-history/v1/products/lol/{puuid}/matches` (or a single game from
/// `/lol-match-history/v1/games/{id}` with `puuid` picking the participant).
pub fn parse_match_history(v: &Value, puuid: &str) -> Vec<MatchSummary> {
    let games = v
        .get("games")
        .and_then(|g| g.get("games").or(Some(g)))
        .and_then(|g| g.as_array())
        .cloned()
        .unwrap_or_default();
    games.iter().filter_map(|g| parse_game(g, puuid)).collect()
}

pub fn parse_game(g: &Value, puuid: &str) -> Option<MatchSummary> {
    let parts = g.get("participants")?.as_array()?;
    // The history list carries only the player's own participant; a full game has all
    // ten, matched through participantIdentities.
    let pid = g
        .get("participantIdentities")
        .and_then(|x| x.as_array())
        .and_then(|ids| {
            ids.iter().find(|id| {
                id.get("player").map(|p| st(p, "puuid") == puuid).unwrap_or(false)
            })
        })
        .map(|id| i(id, "participantId"));
    let p = match pid {
        Some(pid) => parts.iter().find(|p| i(p, "participantId") == pid).or(parts.first())?,
        None => parts.first()?,
    };
    let s = p.get("stats")?;
    let perks: Vec<i64> = (0..6).map(|k| i(s, &format!("perk{k}"))).collect();
    let shards: Vec<i64> = (0..3).map(|k| i(s, &format!("statPerk{k}"))).filter(|x| *x > 0).collect();
    let runes = RunePage { primary: i(s, "perkPrimaryStyle"), sub: i(s, "perkSubStyle"), perks, shards };
    let mut m = MatchSummary {
        game_id: i(g, "gameId"),
        queue_id: i(g, "queueId"),
        created: i(g, "gameCreation"),
        minutes: i(g, "gameDuration") as f64 / 60.0,
        champion_id: i(p, "championId"),
        win: s.get("win").and_then(|x| x.as_bool()).unwrap_or(false),
        kills: i(s, "kills"),
        deaths: i(s, "deaths"),
        assists: i(s, "assists"),
        cs: i(s, "totalMinionsKilled") + i(s, "neutralMinionsKilled"),
        damage: i(s, "totalDamageDealtToChampions"),
        gold: i(s, "goldEarned"),
        vision: i(s, "visionScore"),
        position: p.get("timeline").map(position_of).unwrap_or_default(),
        game_version: st(g, "gameVersion"),
        runes: if runes.is_complete() { Some(runes) } else { None },
        score: 0.0,
    };
    // Remakes / very short games say nothing about a player.
    if m.minutes < 5.0 {
        return None;
    }
    m.score = score_game(&m);
    Some(m)
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Aggregate {
    pub games: usize,
    pub wins: usize,
    pub kills: f64,
    pub deaths: f64,
    pub assists: f64,
    pub score: f64,
}

pub fn aggregate<'a>(ms: impl IntoIterator<Item = &'a MatchSummary>) -> Aggregate {
    let mut a = Aggregate::default();
    for m in ms {
        a.games += 1;
        a.wins += m.win as usize;
        a.kills += m.kills as f64;
        a.deaths += m.deaths as f64;
        a.assists += m.assists as f64;
        a.score += m.score;
    }
    if a.games > 0 {
        let n = a.games as f64;
        a.kills /= n;
        a.deaths /= n;
        a.assists /= n;
        a.score = (a.score / n * 10.0).round() / 10.0;
    }
    a
}

/// Did this player take Cosmic Insight on this champion in the games we can see?
/// `None` when there is nothing to go on.
pub fn cosmic_hint(ms: &[MatchSummary], champion_id: i64) -> Option<bool> {
    let pages: Vec<&RunePage> = ms
        .iter()
        .filter(|m| m.champion_id == champion_id)
        .filter_map(|m| m.runes.as_ref())
        .collect();
    if pages.is_empty() {
        return None;
    }
    let with = pages.iter().filter(|p| p.perks.contains(&COSMIC_INSIGHT_PERK)).count();
    Some(with * 2 >= pages.len())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn game(champ: i64, win: bool, k: i64, d: i64, a: i64, cosmic: bool) -> Value {
        json!({
            "gameId": 1, "queueId": 420, "gameCreation": 1_700_000_000_000i64, "gameDuration": 1800,
            "gameVersion": "16.24.123.4567",
            "participantIdentities": [{"participantId": 1, "player": {"puuid": "me"}}],
            "participants": [{
                "participantId": 1, "championId": champ,
                "timeline": {"lane": "MIDDLE", "role": "SOLO"},
                "stats": {
                    "win": win, "kills": k, "deaths": d, "assists": a,
                    "totalMinionsKilled": 200, "neutralMinionsKilled": 10,
                    "totalDamageDealtToChampions": 22000, "goldEarned": 12000, "visionScore": 20,
                    "perk0": 8112, "perk1": 8143, "perk2": 8138, "perk3": 8135,
                    "perk4": 8345, "perk5": if cosmic { 8347 } else { 8410 },
                    "perkPrimaryStyle": 8100, "perkSubStyle": 8300,
                    "statPerk0": 5008, "statPerk1": 5008, "statPerk2": 5011
                }
            }]
        })
    }

    #[test]
    fn parses_history_and_scores() {
        let v = json!({"games": {"games": [game(103, true, 10, 2, 8, true), game(103, false, 1, 7, 3, false), game(7, true, 5, 5, 5, true)]}});
        let ms = parse_match_history(&v, "me");
        assert_eq!(ms.len(), 3);
        assert_eq!(ms[0].position, "MIDDLE");
        assert_eq!(ms[0].cs, 210);
        assert!(ms[0].score > ms[1].score);
        assert!(ms[0].score <= 10.0 && ms[1].score >= 0.0);
        let r = ms[0].runes.as_ref().unwrap();
        assert_eq!(r.perks[0], 8112);
        assert_eq!(r.shards, vec![5008, 5008, 5011]);
        let a = aggregate(&ms);
        assert_eq!((a.games, a.wins), (3, 2));
        // two Ahri games, one with Cosmic Insight -> counts as yes (half)
        assert_eq!(cosmic_hint(&ms, 103), Some(true));
        assert_eq!(cosmic_hint(&ms, 1), None);
    }

    #[test]
    fn skips_remakes() {
        let mut g = game(103, false, 0, 0, 0, false);
        g["gameDuration"] = json!(180);
        assert!(parse_match_history(&json!({"games": {"games": [g]}}), "me").is_empty());
    }
}
