//! Rank (MMR) sorgusu ve önbelleği (rank.py portu).

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use serde_json::Value;

use crate::consts::BEFORE_ASCENDANT;
use crate::data::Content;
use crate::riot::Riot;
use crate::util::log;

#[derive(Clone, Debug, Default)]
pub struct RankInfo {
    pub rank: i64,
    pub rr: i64,
    pub peak: i64,
    pub win_rate: String,
    pub games: i64,
    pub peak_act: String,
    pub peak_ep: String,
}

type Cached = Option<(u16, Value)>;

pub struct Rank {
    riot: Arc<Riot>,
    content: Arc<Content>,
    map: Mutex<HashMap<String, Cached>>,
}

fn as_i64(v: &Value) -> Option<i64> {
    v.as_i64().or_else(|| v.as_str().and_then(|s| s.parse().ok()))
}

impl Rank {
    pub fn new(riot: Arc<Riot>, content: Arc<Content>) -> Rank {
        Rank { riot, content, map: Mutex::new(HashMap::new()) }
    }

    pub fn has(&self, puuid: &str) -> bool {
        self.map.lock().map(|m| m.contains_key(puuid)).unwrap_or(false)
    }

    pub fn invalidate(&self) {
        if let Ok(mut m) = self.map.lock() {
            m.clear();
        }
    }

    pub fn request(&self, puuid: &str) -> Cached {
        if let Ok(m) = self.map.lock() {
            if let Some(c) = m.get(puuid) {
                return c.clone();
            }
        }
        let resp = self
            .riot
            .fetch("pd", &format!("/mmr/v1/players/{puuid}"), "get")
            .map(|r| (r.status, r.json));
        if let Ok(mut m) = self.map.lock() {
            m.insert(puuid.to_string(), resp.clone());
        }
        resp
    }

    pub fn get_rank(&self, puuid: &str, season_id: &str) -> RankInfo {
        let resp = self.request(puuid);
        let mut out = RankInfo::default();
        let ok_json: Option<&Value> = match &resp {
            Some((s, v)) if (200..300).contains(s) => Some(v),
            Some((s, _)) => {
                log(format!("rank alınamadı, kod {s}"));
                None
            }
            None => {
                log("rank isteği başarısız: yanıt yok");
                None
            }
        };

        if let Some(r) = ok_json {
            let info = &r["QueueSkills"]["competitive"]["SeasonalInfoBySeasonID"][season_id];
            if let Some(tier) = as_i64(&info["CompetitiveTier"]) {
                if tier >= 21 {
                    out.rank = tier;
                    out.rr = as_i64(&info["RankedRating"]).unwrap_or(0);
                } else if ![0, 1, 2].contains(&tier) {
                    out.rank = tier;
                    out.rr = as_i64(&info["RankedRating"]).unwrap_or(0);
                }
            }
        }

        let mut max_rank = out.rank;
        let mut max_season = season_id.to_string();
        match ok_json {
            Some(r) => {
                let seasons = r["QueueSkills"]["competitive"]["SeasonalInfoBySeasonID"].as_object();
                if let Some(seasons) = seasons {
                    for (sid, s) in seasons {
                        if let Some(wins) = s["WinsByTier"].as_object() {
                            for key in wins.keys() {
                                let Ok(mut t) = key.parse::<i64>() else { continue };
                                if BEFORE_ASCENDANT.contains(&sid.as_str()) && t > 20 {
                                    t += 3;
                                }
                                if t > max_rank {
                                    max_rank = t;
                                    max_season = sid.clone();
                                }
                            }
                        }
                    }
                }
                out.peak = max_rank;
                let cur = seasons.and_then(|s| s.get(season_id));
                match cur {
                    Some(c) => {
                        let wins = as_i64(&c["NumberOfWinsWithPlacements"]);
                        let games = as_i64(&c["NumberOfGames"]);
                        match (wins, games) {
                            (Some(w), Some(g)) => {
                                out.games = g;
                                out.win_rate = if g == 0 {
                                    "100".into()
                                } else {
                                    ((w as f64 / g as f64 * 100.0) as i64).to_string()
                                };
                            }
                            _ => out.win_rate = "N/A".into(),
                        }
                    }
                    None => out.win_rate = "N/A".into(),
                }
            }
            None => {
                out.peak = max_rank;
                out.win_rate = "N/A".into();
            }
        }

        let (act, ep) = self.content.act_episode(&max_season);
        out.peak_act = act.unwrap_or_default();
        out.peak_ep = ep.unwrap_or_default();
        out
    }
}
