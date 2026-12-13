//! Parsing of the Live Client Data API (`https://127.0.0.1:2999/liveclientdata/allgamedata`).

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Ionian Boots of Lucidity and other summoner-haste items: (item id, haste).
pub const SUMMONER_HASTE_ITEMS: &[(i64, f64)] = &[(3158, 10.0), (3171, 10.0)];
/// Cosmic Insight (Inspiration tree) grants 18 summoner spell haste.
pub const COSMIC_INSIGHT_HASTE: f64 = 18.0;
pub const INSPIRATION_TREE_ID: i64 = 8300;
pub const FLASH_BASE_CD: f64 = 300.0;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Player {
    /// Localised champion name as shown in game, e.g. "犽宿".
    pub champion_name: String,
    /// Data Dragon id, e.g. "Yasuo" / "MonkeyKing".
    pub champion_id: String,
    pub riot_id: String,
    pub team: String,
    /// TOP / JUNGLE / MIDDLE / BOTTOM / UTILITY or empty.
    pub position: String,
    pub has_flash: bool,
    /// 1 = D, 2 = F (default keys), 0 = none.
    pub flash_slot: u8,
    pub item_haste: f64,
    pub uses_inspiration: bool,
    pub is_bot: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct GameInfo {
    pub game_time: f64,
    pub game_mode: String,
    pub allies: Vec<Player>,
    pub enemies: Vec<Player>,
    /// Whether the active player has Cosmic Insight (we only know our own minor runes).
    pub self_has_cosmic: bool,
    /// "ORDER" (blue side) or "CHAOS" (red side); empty if unknown.
    #[serde(default)]
    pub my_team: String,
    /// Timers the game itself does not show (inhibitor respawns, Baron / Elder buffs).
    #[serde(default)]
    pub objectives: Vec<Objective>,
}

/// Inhibitors respawn 5 minutes after they die.
pub const INHIB_RESPAWN: f64 = 300.0;
/// Hand of Baron lasts 3 minutes.
pub const BARON_BUFF: f64 = 180.0;
/// Aspect of the Dragon (Elder) lasts 150 seconds.
pub const ELDER_BUFF: f64 = 150.0;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Objective {
    /// "inhib" | "baron" | "elder"
    pub kind: String,
    /// For "inhib": whose inhibitor is down. For buffs: who has the buff. "ally" | "enemy".
    pub side: String,
    /// "TOP" | "MID" | "BOT" for inhibitors, "" for buffs.
    pub lane: String,
    /// Game time when the inhibitor is back / the buff runs out.
    pub ends_at: f64,
}

/// "Barracks_T1_L1" -> ("ORDER", "TOP").
fn inhib_of(name: &str) -> Option<(&'static str, &'static str)> {
    let team = if name.contains("_T1_") {
        "ORDER"
    } else if name.contains("_T2_") {
        "CHAOS"
    } else {
        return None;
    };
    let lane = if name.ends_with("L1") {
        "TOP"
    } else if name.ends_with("C1") {
        "MID"
    } else if name.ends_with("R1") {
        "BOT"
    } else {
        ""
    };
    Some((team, lane))
}

/// Objective timers from the event list of `allgamedata`.
pub fn parse_objectives(v: &Value, players: &[Player], my_team: &str, game_time: f64) -> Vec<Objective> {
    let events = v
        .get("events")
        .and_then(|e| e.get("Events"))
        .and_then(|e| e.as_array())
        .cloned()
        .unwrap_or_default();
    let team_of = |name: &str| -> Option<String> {
        if name.is_empty() {
            return None;
        }
        players
            .iter()
            .find(|p| {
                p.riot_id == name || p.riot_id.split('#').next() == Some(name)
            })
            .map(|p| p.team.clone())
    };
    let side = |team: &str| if team == my_team { "ally" } else { "enemy" };
    // inhibitor key "ORDER/TOP" -> respawn time
    let mut inhibs: Vec<(String, String, f64)> = Vec::new();
    let mut out = Vec::new();
    for e in &events {
        let t = e.get("EventTime").and_then(|x| x.as_f64()).unwrap_or(0.0);
        match s(e, "EventName").as_str() {
            "InhibKilled" => {
                if let Some((team, lane)) = inhib_of(&s(e, "InhibKilled")) {
                    inhibs.retain(|(tm, ln, _)| !(tm == team && ln == lane));
                    inhibs.push((team.into(), lane.into(), t + INHIB_RESPAWN));
                }
            }
            "InhibRespawned" => {
                if let Some((team, lane)) = inhib_of(&s(e, "InhibRespawned")) {
                    inhibs.retain(|(tm, ln, _)| !(tm == team && ln == lane));
                }
            }
            "BaronKill" | "DragonKill" => {
                let elder = s(e, "EventName") == "DragonKill";
                if elder && s(e, "DragonType") != "Elder" {
                    continue;
                }
                if let Some(team) = team_of(&s(e, "KillerName")) {
                    let ends = t + if elder { ELDER_BUFF } else { BARON_BUFF };
                    let kind = if elder { "elder" } else { "baron" };
                    out.retain(|o: &Objective| o.kind != kind);
                    out.push(Objective { kind: kind.into(), side: side(&team).into(), lane: String::new(), ends_at: ends });
                }
            }
            _ => {}
        }
    }
    for (team, lane, ends) in inhibs {
        out.push(Objective { kind: "inhib".into(), side: side(&team).into(), lane, ends_at: ends });
    }
    out.retain(|o| o.ends_at > game_time);
    out.sort_by(|a, b| a.ends_at.partial_cmp(&b.ends_at).unwrap_or(std::cmp::Ordering::Equal));
    out
}

fn s(v: &Value, k: &str) -> String {
    v.get(k).and_then(|x| x.as_str()).unwrap_or_default().to_string()
}

fn champion_id_from_raw(raw: &str) -> String {
    // "game_character_displayname_MonkeyKing" -> "MonkeyKing"
    raw.rsplit('_').next().unwrap_or(raw).to_string()
}

fn is_flash(spell: &Value) -> bool {
    let raw = s(spell, "rawDisplayName");
    raw.contains("SummonerFlash") || raw.contains("Flash")
}

pub fn parse_player(p: &Value) -> Player {
    let spells = p.get("summonerSpells").cloned().unwrap_or(Value::Null);
    let one = spells.get("summonerSpellOne").cloned().unwrap_or(Value::Null);
    let two = spells.get("summonerSpellTwo").cloned().unwrap_or(Value::Null);
    let flash_slot = if is_flash(&one) {
        1
    } else if is_flash(&two) {
        2
    } else {
        0
    };
    let item_haste = p
        .get("items")
        .and_then(|i| i.as_array())
        .map(|items| {
            items
                .iter()
                .filter_map(|it| it.get("itemID").and_then(|x| x.as_i64()))
                .filter_map(|id| SUMMONER_HASTE_ITEMS.iter().find(|(i, _)| *i == id).map(|(_, h)| *h))
                .sum()
        })
        .unwrap_or(0.0);
    let runes = p.get("runes").cloned().unwrap_or(Value::Null);
    let tree = |k: &str| runes.get(k).and_then(|t| t.get("id")).and_then(|x| x.as_i64());
    let uses_inspiration = tree("primaryRuneTree") == Some(INSPIRATION_TREE_ID)
        || tree("secondaryRuneTree") == Some(INSPIRATION_TREE_ID);
    let riot_id = {
        let r = s(p, "riotId");
        if r.is_empty() {
            s(p, "summonerName")
        } else {
            r
        }
    };
    let raw_champ = s(p, "rawChampionName");
    Player {
        champion_name: s(p, "championName"),
        champion_id: if raw_champ.is_empty() { s(p, "championName") } else { champion_id_from_raw(&raw_champ) },
        riot_id,
        team: s(p, "team"),
        position: s(p, "position"),
        has_flash: flash_slot != 0,
        flash_slot,
        item_haste,
        uses_inspiration,
        is_bot: p.get("isBot").and_then(|x| x.as_bool()).unwrap_or(false),
    }
}

fn position_order(pos: &str) -> u8 {
    match pos {
        "TOP" => 0,
        "JUNGLE" => 1,
        "MIDDLE" | "MID" => 2,
        "BOTTOM" | "ADC" => 3,
        "UTILITY" | "SUPPORT" => 4,
        _ => 5,
    }
}

/// Parse the full `allgamedata` payload. Returns None when the payload is not a game
/// (e.g. the loading screen returns an error object).
pub fn parse_all_game_data(v: &Value) -> Option<GameInfo> {
    let players = v.get("allPlayers")?.as_array()?;
    if players.is_empty() {
        return None;
    }
    let game_data = v.get("gameData")?;
    let game_time = game_data.get("gameTime").and_then(|x| x.as_f64()).unwrap_or(0.0);
    let game_mode = s(game_data, "gameMode");

    let active = v.get("activePlayer").cloned().unwrap_or(Value::Null);
    let active_id = {
        let r = s(&active, "riotId");
        if r.is_empty() {
            s(&active, "summonerName")
        } else {
            r
        }
    };
    let parsed: Vec<Player> = players.iter().map(parse_player).collect();
    let my_team = parsed
        .iter()
        .find(|p| !active_id.is_empty() && p.riot_id == active_id)
        .map(|p| p.team.clone())
        .unwrap_or_else(|| "ORDER".to_string());

    let self_has_cosmic = active
        .get("fullRunes")
        .and_then(|r| r.get("generalRunes"))
        .and_then(|g| g.as_array())
        .map(|g| g.iter().any(|r| r.get("id").and_then(|x| x.as_i64()) == Some(8347)))
        .unwrap_or(false);

    let mut allies: Vec<Player> = parsed.iter().filter(|p| p.team == my_team).cloned().collect();
    let mut enemies: Vec<Player> = parsed.iter().filter(|p| p.team != my_team).cloned().collect();
    // Keep the API order for unknown positions (stable sort).
    allies.sort_by_key(|p| position_order(&p.position));
    enemies.sort_by_key(|p| position_order(&p.position));

    let objectives = parse_objectives(v, &parsed, &my_team, game_time);
    Some(GameInfo {
        game_time,
        game_mode,
        allies,
        enemies,
        self_has_cosmic,
        my_team,
        objectives,
    })
}

/// Champion info from the LCU's `champion-summary.json`: id -> (Data Dragon alias, localised name).
pub type ChampionTable = std::collections::HashMap<i64, (String, String)>;

pub fn parse_champion_summary(v: &Value) -> ChampionTable {
    let mut t = ChampionTable::new();
    if let Some(arr) = v.as_array() {
        for c in arr {
            let id = c.get("id").and_then(|x| x.as_i64()).unwrap_or(-1);
            if id <= 0 {
                continue;
            }
            t.insert(id, (s(c, "alias"), s(c, "name")));
        }
    }
    t
}

pub const FLASH_SPELL_ID: i64 = 4;

/// Build the roster from `lol-gameflow/v1/session` while the loading screen is shown
/// (the Live Client API only starts answering once the game itself is running).
/// `my_puuid` identifies our team. Returns None if enemy champions are not known yet.
pub fn parse_gameflow_session(v: &Value, my_puuid: &str, champs: &ChampionTable) -> Option<GameInfo> {
    let gd = v.get("gameData")?;
    let team_one = gd.get("teamOne").and_then(|t| t.as_array()).cloned().unwrap_or_default();
    let team_two = gd.get("teamTwo").and_then(|t| t.as_array()).cloned().unwrap_or_default();
    if team_one.is_empty() && team_two.is_empty() {
        return None;
    }
    let selections = gd
        .get("playerChampionSelections")
        .and_then(|t| t.as_array())
        .cloned()
        .unwrap_or_default();

    let ident = |p: &Value| -> Vec<String> {
        ["puuid", "summonerInternalName", "summonerName", "gameName"]
            .iter()
            .map(|k| s(p, k))
            .filter(|x| !x.is_empty())
            .collect()
    };
    let in_team = |team: &[Value]| team.iter().any(|p| !my_puuid.is_empty() && s(p, "puuid") == my_puuid);
    let (mine, theirs, my_name, their_name) = if in_team(&team_two) {
        (team_two, team_one, "CHAOS", "ORDER")
    } else {
        (team_one, team_two, "ORDER", "CHAOS")
    };

    let to_player = |p: &Value, team: &str| -> Option<Player> {
        let cid = p.get("championId").and_then(|x| x.as_i64()).unwrap_or(0);
        if cid <= 0 {
            return None;
        }
        let (alias, name) = champs.get(&cid).cloned().unwrap_or_else(|| (cid.to_string(), cid.to_string()));
        let ids = ident(p);
        let sel = selections.iter().find(|sel| {
            let sid = ident(sel);
            sid.iter().any(|x| ids.contains(x))
        });
        let sel = sel.or_else(|| {
            // Fall back to champion id (unique per game in normal modes).
            selections.iter().find(|sel| sel.get("championId").and_then(|x| x.as_i64()) == Some(cid))
        });
        let (spell1, spell2) = sel
            .map(|x| {
                (
                    x.get("spell1Id").and_then(|v| v.as_i64()).unwrap_or(0),
                    x.get("spell2Id").and_then(|v| v.as_i64()).unwrap_or(0),
                )
            })
            .unwrap_or((0, 0));
        let flash_slot = if spell1 == FLASH_SPELL_ID {
            1
        } else if spell2 == FLASH_SPELL_ID {
            2
        } else if spell1 == 0 && spell2 == 0 {
            // Spells unknown: assume Flash until the live data says otherwise.
            1
        } else {
            0
        };
        let position = {
            let p1 = s(p, "selectedPosition");
            if p1.is_empty() || p1 == "NONE" { s(p, "assignedPosition") } else { p1 }
        };
        Some(Player {
            champion_name: name,
            champion_id: alias,
            riot_id: ids.first().cloned().unwrap_or_default(),
            team: team.into(),
            position: position.to_uppercase(),
            has_flash: flash_slot != 0,
            flash_slot,
            item_haste: 0.0,
            uses_inspiration: false,
            is_bot: false,
        })
    };
    let mut allies: Vec<Player> = mine.iter().filter_map(|p| to_player(p, my_name)).collect();
    let mut enemies: Vec<Player> = theirs.iter().filter_map(|p| to_player(p, their_name)).collect();
    if enemies.is_empty() {
        return None;
    }
    allies.sort_by_key(|p| position_order(&p.position));
    enemies.sort_by_key(|p| position_order(&p.position));
    Some(GameInfo {
        game_time: 0.0,
        game_mode: v
            .get("map")
            .and_then(|m| m.get("gameMode"))
            .and_then(|x| x.as_str())
            .unwrap_or("CLASSIC")
            .to_string(),
        allies,
        enemies,
        self_has_cosmic: false,
        my_team: my_name.into(),
        objectives: vec![],
    })
}

/// Flash cooldown after summoner spell haste.
pub fn flash_cooldown(haste: f64) -> f64 {
    FLASH_BASE_CD * 100.0 / (100.0 + haste.max(0.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_sample() {
        let v: Value = serde_json::from_str(include_str!("../testdata/allgamedata.json")).unwrap();
        let g = parse_all_game_data(&v).unwrap();
        assert_eq!(g.allies.len(), 2);
        assert_eq!(g.enemies.len(), 2);
        assert_eq!(g.enemies[0].champion_id, "LeeSin");
        assert_eq!(g.enemies[0].champion_name, "李星");
        assert_eq!(g.enemies[0].flash_slot, 2);
        assert_eq!(g.enemies[1].champion_id, "Yasuo");
        assert_eq!(g.enemies[1].flash_slot, 1);
        assert_eq!(g.enemies[1].item_haste, 10.0);
        assert!(g.enemies[1].uses_inspiration);
        assert!((g.game_time - 337.5).abs() < 1e-6);
    }

    #[test]
    fn parses_gameflow_session() {
        let v: Value = serde_json::from_str(include_str!("../testdata/gameflow_session.json")).unwrap();
        let champs = parse_champion_summary(
            &serde_json::from_str(include_str!("../testdata/champion_summary.json")).unwrap(),
        );
        let g = parse_gameflow_session(&v, "me-puuid", &champs).unwrap();
        assert_eq!(g.allies.len(), 2);
        assert_eq!(g.enemies.len(), 2);
        assert_eq!(g.enemies[0].champion_id, "LeeSin");
        assert_eq!(g.enemies[0].champion_name, "李星");
        assert_eq!(g.enemies[0].flash_slot, 2);
        assert_eq!(g.enemies[1].champion_id, "Yasuo");
        assert_eq!(g.enemies[1].flash_slot, 1);
        assert_eq!(g.enemies[1].position, "BOTTOM");
        // a team without champions yet -> None
        let empty: Value = serde_json::json!({"gameData": {"teamOne": [], "teamTwo": []}});
        assert!(parse_gameflow_session(&empty, "me-puuid", &champs).is_none());
    }

    #[test]
    fn cooldowns() {
        assert_eq!(flash_cooldown(0.0), 300.0);
        assert!((flash_cooldown(18.0) - 254.237).abs() < 0.01);
        assert!((flash_cooldown(28.0) - 234.375).abs() < 0.01);
    }
}

#[cfg(test)]
mod objective_tests {
    use super::*;
    use serde_json::json;

    fn player(riot: &str, team: &str) -> Player {
        Player {
            champion_name: String::new(),
            champion_id: String::new(),
            riot_id: riot.into(),
            team: team.into(),
            position: String::new(),
            has_flash: true,
            flash_slot: 1,
            item_haste: 0.0,
            uses_inspiration: false,
            is_bot: false,
        }
    }

    #[test]
    fn inhibitors_and_buffs() {
        let players = vec![player("Me#TW1", "ORDER"), player("Them#KR", "CHAOS")];
        let v = json!({"events": {"Events": [
            {"EventName": "InhibKilled", "EventTime": 1500.0, "InhibKilled": "Barracks_T2_C1"},
            {"EventName": "InhibKilled", "EventTime": 1510.0, "InhibKilled": "Barracks_T1_R1"},
            {"EventName": "InhibRespawned", "EventTime": 1810.0, "InhibRespawned": "Barracks_T1_R1"},
            {"EventName": "BaronKill", "EventTime": 1700.0, "KillerName": "Me"},
            {"EventName": "DragonKill", "EventTime": 1720.0, "KillerName": "Them#KR", "DragonType": "Elder"},
            {"EventName": "DragonKill", "EventTime": 1730.0, "KillerName": "Me#TW1", "DragonType": "Fire"}
        ]}});
        let o = parse_objectives(&v, &players, "ORDER", 1750.0);
        assert_eq!(o.len(), 3);
        let inhib = o.iter().find(|x| x.kind == "inhib").unwrap();
        assert_eq!((inhib.side.as_str(), inhib.lane.as_str(), inhib.ends_at), ("enemy", "MID", 1800.0));
        let baron = o.iter().find(|x| x.kind == "baron").unwrap();
        assert_eq!((baron.side.as_str(), baron.ends_at), ("ally", 1880.0));
        let elder = o.iter().find(|x| x.kind == "elder").unwrap();
        assert_eq!(elder.side, "enemy");
        // the bot inhibitor came back already; past the buffs nothing is left
        assert!(parse_objectives(&v, &players, "ORDER", 1900.0).is_empty());
    }
}
