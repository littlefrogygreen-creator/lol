//! Rune suggestions backed by the League client:
//! - the client's own recommended pages,
//! - applying a page to the client.
//!
//! The old background collector of top-ranked players' rune pages was removed: it sent
//! a steady stream of match-history requests through the player's own client.

use crate::helper::SharedState;
use helper_core::scout::RunePage;
use serde::Serialize;
use serde_json::{json, Value};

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

/// Deletes the cache the old high-elo collector left in the config folder.
pub fn remove_old_cache(shared: &SharedState) {
    if let Some(dir) = shared.config_path.parent() {
        let _ = std::fs::remove_file(dir.join("highelo-runes.json"));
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
