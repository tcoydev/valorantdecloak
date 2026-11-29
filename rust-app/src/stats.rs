//! Son 5 competitive maçtan K/D ve HS% (player_stats.py portu).

use std::collections::HashMap;
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

use serde_json::Value;

use crate::riot::Riot;
use crate::util::{gs, log, sleep};

const RECENT: usize = 5;
const MAX_ATTEMPTS: usize = 3;
const MATCH_CACHE_LIMIT: usize = 300;
const STATS_TTL: u64 = 15 * 60;
const EMPTY_TTL: u64 = 10 * 60;
const FAIL_TTL: u64 = 60;

#[derive(Clone, Debug, Default)]
pub struct Stats {
    pub kd: Option<f64>,
    pub hs: Option<i64>,
}

struct Semaphore {
    n: Mutex<usize>,
    cv: Condvar,
}

impl Semaphore {
    fn acquire(&self) {
        let mut g = self.n.lock().unwrap_or_else(|e| e.into_inner());
        while *g == 0 {
            g = self.cv.wait(g).unwrap_or_else(|e| e.into_inner());
        }
        *g -= 1;
    }
    fn release(&self) {
        let mut g = self.n.lock().unwrap_or_else(|e| e.into_inner());
        *g += 1;
        self.cv.notify_one();
    }
}

type Summary = HashMap<String, [i64; 4]>;

pub struct PlayerStats {
    riot: Arc<Riot>,
    cache: Mutex<HashMap<String, (Stats, Instant)>>,
    matches: Mutex<HashMap<String, Arc<Summary>>>,
    sem: Semaphore,
}

impl PlayerStats {
    pub fn new(riot: Arc<Riot>) -> PlayerStats {
        PlayerStats {
            riot,
            cache: Mutex::new(HashMap::new()),
            matches: Mutex::new(HashMap::new()),
            sem: Semaphore { n: Mutex::new(4), cv: Condvar::new() },
        }
    }

    /// Ağa çıkmadan taze sonuç.
    pub fn peek(&self, puuid: &str) -> Option<Stats> {
        let c = self.cache.lock().ok()?;
        let (s, exp) = c.get(puuid)?;
        if Instant::now() < *exp { Some(s.clone()) } else { None }
    }

    pub fn get(&self, puuid: &str) -> Stats {
        if let Some(s) = self.peek(puuid) {
            return s;
        }
        let (stats, ttl) = match self.compute(puuid) {
            None => (Stats::default(), FAIL_TTL),
            Some((s, 0)) => (s, EMPTY_TTL),
            Some((s, _)) => (s, STATS_TTL),
        };
        if let Ok(mut c) = self.cache.lock() {
            c.insert(puuid.to_string(), (stats.clone(), Instant::now() + Duration::from_secs(ttl)));
        }
        stats
    }

    fn pd_get(&self, endpoint: &str) -> Option<Value> {
        for attempt in 0..MAX_ATTEMPTS {
            let r = match self.riot.pd_get_once(endpoint) {
                Ok(r) => r,
                Err(e) => {
                    log(format!("riot pd isteği başarısız ({endpoint}): {e}"));
                    return None;
                }
            };
            match r.status {
                200 => return Some(r.json),
                429 => {
                    sleep(1.5 * (attempt as f64 + 1.0));
                }
                400 | 401 | 403 if attempt == 0 => {
                    if self.riot.headers(true).is_none() {
                        return None;
                    }
                }
                404 => return None,
                s => {
                    log(format!("riot pd hata kodu {s}: {endpoint}"));
                    return None;
                }
            }
        }
        None
    }

    fn recent_ids(&self, puuid: &str) -> Option<Vec<String>> {
        let v = self.pd_get(&format!(
            "/match-history/v1/history/{puuid}?startIndex=0&endIndex={RECENT}&queue=competitive"
        ))?;
        let hist = v["History"].as_array().cloned().unwrap_or_default();
        Some(
            hist.iter()
                .filter(|h| h["MatchID"].as_str().is_some())
                .filter(|h| h["QueueID"].as_str().unwrap_or("competitive") == "competitive")
                .filter_map(|h| h["MatchID"].as_str().map(String::from))
                .take(RECENT)
                .collect(),
        )
    }

    fn summary(&self, match_id: &str) -> Option<Arc<Summary>> {
        if let Ok(m) = self.matches.lock() {
            if let Some(s) = m.get(match_id) {
                return Some(s.clone());
            }
        }
        self.sem.acquire();
        let data = self.pd_get(&format!("/match-details/v1/matches/{match_id}"));
        self.sem.release();
        let data = data?;

        let mut summary: Summary = HashMap::new();
        for p in data["players"].as_array().cloned().unwrap_or_default() {
            let subject = gs(&p, "subject");
            if subject.is_empty() {
                continue;
            }
            let st = &p["stats"];
            summary.insert(
                subject,
                [st["kills"].as_i64().unwrap_or(0), st["deaths"].as_i64().unwrap_or(0), 0, 0],
            );
        }
        for rnd in data["roundResults"].as_array().cloned().unwrap_or_default() {
            for ps in rnd["playerStats"].as_array().cloned().unwrap_or_default() {
                let Some(entry) = summary.get_mut(&gs(&ps, "subject")) else { continue };
                for d in ps["damage"].as_array().cloned().unwrap_or_default() {
                    let head = d["headshots"].as_i64().unwrap_or(0);
                    entry[2] += head;
                    entry[3] += head
                        + d["bodyshots"].as_i64().unwrap_or(0)
                        + d["legshots"].as_i64().unwrap_or(0);
                }
            }
        }
        let arc = Arc::new(summary);
        if let Ok(mut m) = self.matches.lock() {
            if m.len() >= MATCH_CACHE_LIMIT {
                m.clear();
            }
            m.insert(match_id.to_string(), arc.clone());
        }
        Some(arc)
    }

    /// (Stats, sayılan maç adedi); Riot'tan hiç veri yoksa None.
    fn compute(&self, puuid: &str) -> Option<(Stats, usize)> {
        let ids = self.recent_ids(puuid)?;
        if ids.is_empty() {
            return Some((Stats::default(), 0));
        }
        let (mut kills, mut deaths, mut head, mut shots, mut counted) = (0, 0, 0, 0, 0usize);
        for id in ids {
            let Some(sum) = self.summary(&id) else { continue };
            let Some(e) = sum.get(puuid) else { continue };
            counted += 1;
            kills += e[0];
            deaths += e[1];
            head += e[2];
            shots += e[3];
        }
        if counted == 0 {
            return None;
        }
        let kd = (kills as f64 / deaths.max(1) as f64 * 100.0).round() / 100.0;
        let hs = if shots > 0 {
            Some((head as f64 / shots as f64 * 100.0).round() as i64)
        } else {
            None
        };
        Some((Stats { kd: Some(kd), hs }, counted))
    }
}
