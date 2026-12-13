//! High-elo rune data: rune pages that the top-ranked players on the user's server
//! used in recent ranked games, collected from their match history through the client.

use crate::scout::{MatchSummary, RunePage};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Sample {
    pub champion_id: i64,
    pub position: String,
    pub page: RunePage,
    pub win: bool,
    pub game_id: i64,
    pub created: i64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct HighEloStore {
    /// Unix seconds of the last completed crawl.
    pub updated_at: i64,
    /// Players looked at in the current crawl (so a restart continues).
    pub done: Vec<String>,
    pub samples: Vec<Sample>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PageStat {
    pub page: RunePage,
    pub games: usize,
    pub wins: usize,
}

pub const RANKED_SOLO: i64 = 420;

impl HighEloStore {
    /// Add one player's ranked games (deduplicated by game + champion).
    pub fn add_games(&mut self, games: &[MatchSummary]) {
        for m in games.iter().filter(|m| m.queue_id == RANKED_SOLO) {
            let Some(page) = &m.runes else { continue };
            if self.samples.iter().any(|s| s.game_id == m.game_id && s.champion_id == m.champion_id) {
                continue;
            }
            self.samples.push(Sample {
                champion_id: m.champion_id,
                position: m.position.clone(),
                page: page.clone(),
                win: m.win,
                game_id: m.game_id,
                created: m.created,
            });
        }
    }

    /// Drop samples older than `max_age_days` (relative to `now_ms`).
    pub fn prune(&mut self, now_ms: i64, max_age_days: i64) {
        let cutoff = now_ms - max_age_days * 86_400_000;
        self.samples.retain(|s| s.created >= cutoff);
    }

    pub fn count(&self, champion_id: i64) -> usize {
        self.samples.iter().filter(|s| s.champion_id == champion_id).count()
    }

    /// The most used full pages for a champion (optionally one position), best first.
    pub fn top_pages(&self, champion_id: i64, position: &str, limit: usize) -> Vec<PageStat> {
        let pick: Vec<&Sample> = {
            let all: Vec<&Sample> = self.samples.iter().filter(|s| s.champion_id == champion_id).collect();
            let at: Vec<&Sample> = all.iter().copied().filter(|s| !position.is_empty() && s.position == position).collect();
            // Fall back to every position when this one has too few games.
            if at.len() >= 3 { at } else { all }
        };
        let mut groups: HashMap<(i64, i64, Vec<i64>), Vec<&Sample>> = HashMap::new();
        for s in pick {
            groups.entry((s.page.primary, s.page.sub, s.page.perks.clone())).or_default().push(s);
        }
        let mut out: Vec<PageStat> = groups
            .into_values()
            .map(|g| {
                // Most common shards inside the group.
                let mut shard_count: HashMap<&Vec<i64>, usize> = HashMap::new();
                for s in &g {
                    if s.page.shards.len() == 3 {
                        *shard_count.entry(&s.page.shards).or_default() += 1;
                    }
                }
                let shards = shard_count.into_iter().max_by_key(|(_, n)| *n).map(|(k, _)| k.clone()).unwrap_or_default();
                let mut page = g[0].page.clone();
                page.shards = shards;
                PageStat { page, games: g.len(), wins: g.iter().filter(|s| s.win).count() }
            })
            .collect();
        out.sort_by(|a, b| b.games.cmp(&a.games).then(b.wins.cmp(&a.wins)));
        out.truncate(limit);
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn m(game: i64, champ: i64, keystone: i64, win: bool) -> MatchSummary {
        MatchSummary {
            game_id: game,
            queue_id: RANKED_SOLO,
            created: 1_000,
            minutes: 30.0,
            champion_id: champ,
            win,
            kills: 1,
            deaths: 1,
            assists: 1,
            cs: 0,
            damage: 0,
            gold: 0,
            vision: 0,
            position: "MIDDLE".into(),
            game_version: String::new(),
            runes: Some(RunePage {
                primary: 8100,
                sub: 8300,
                perks: vec![keystone, 2, 3, 4, 5, 6],
                shards: vec![5008, 5008, 5011],
            }),
            score: 5.0,
        }
    }

    #[test]
    fn top_pages_group_and_rank() {
        let mut st = HighEloStore::default();
        st.add_games(&[m(1, 103, 8112, true), m(2, 103, 8112, false), m(3, 103, 8128, true), m(4, 7, 8112, true)]);
        st.add_games(&[m(1, 103, 8112, true)]); // same game from a second player's list
        assert_eq!(st.count(103), 3);
        let top = st.top_pages(103, "MIDDLE", 3);
        assert_eq!(top[0].page.perks[0], 8112);
        assert_eq!((top[0].games, top[0].wins), (2, 1));
        assert_eq!(top[0].page.shards, vec![5008, 5008, 5011]);
        assert_eq!(top.len(), 2);
    }
}
