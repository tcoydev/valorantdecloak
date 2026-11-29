//! Geçmiş maçların partyId'lerinden gerçek premade tespiti (premades.py portu).

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde_json::Value;

use crate::riot::Riot;
use crate::util::{gs, log};

const HISTORY_TTL: u64 = 600;
const DISK_MAX: usize = 1500;
const DEPTH: usize = 3;

type PartyMap = HashMap<String, String>;

pub struct Premades {
    riot: Arc<Riot>,
    history: Mutex<HashMap<String, (Vec<String>, Instant)>>,
    party_maps: Mutex<Vec<(String, PartyMap)>>,
    results: Mutex<HashMap<String, HashMap<String, u32>>>,
    inflight: Mutex<HashSet<String>>,
    current: Mutex<String>,
}

fn cache_path() -> std::path::PathBuf {
    let base = std::env::var("APPDATA").unwrap_or_else(|_| ".".into());
    std::path::Path::new(&base).join("decloak").join("premade_cache.json")
}

impl Premades {
    pub fn new(riot: Arc<Riot>) -> Premades {
        let mut maps: Vec<(String, PartyMap)> = Vec::new();
        if let Ok(text) = std::fs::read_to_string(cache_path()) {
            if let Ok(Value::Object(o)) = serde_json::from_str::<Value>(&text) {
                for (k, v) in o {
                    if let Some(m) = v.as_object() {
                        let pm: PartyMap = m
                            .iter()
                            .filter_map(|(a, b)| b.as_str().map(|s| (a.clone(), s.to_string())))
                            .collect();
                        maps.push((k, pm));
                    }
                }
                log(format!("premade cache yüklendi: {} maç", maps.len()));
            }
        }
        Premades {
            riot,
            history: Mutex::new(HashMap::new()),
            party_maps: Mutex::new(maps),
            results: Mutex::new(HashMap::new()),
            inflight: Mutex::new(HashSet::new()),
            current: Mutex::new(String::new()),
        }
    }

    /// Sonuç hazırsa hemen, değilse arka planda hesaplayıp `apply` ile döndürür.
    pub fn update_for_match(
        self: &Arc<Self>,
        match_id: &str,
        puuids: Vec<String>,
        apply: impl Fn(&HashMap<String, u32>) + Send + 'static,
    ) {
        if match_id.is_empty() || puuids.is_empty() {
            return;
        }
        if let Ok(mut c) = self.current.lock() {
            *c = match_id.to_string();
        }
        if let Some(cached) = self.results.lock().ok().and_then(|r| r.get(match_id).cloned()) {
            apply(&cached);
            return;
        }
        let start = self
            .inflight
            .lock()
            .map(|mut s| s.insert(match_id.to_string()))
            .unwrap_or(false);
        if !start {
            return;
        }
        let me = self.clone();
        let mid = match_id.to_string();
        std::thread::spawn(move || {
            let groups = me.compute(&mid, &puuids);
            if let Ok(mut s) = me.inflight.lock() {
                s.remove(&mid);
            }
            if let Ok(mut r) = me.results.lock() {
                r.insert(mid.clone(), groups.clone());
            }
            me.save();
            let still_current = me.current.lock().map(|c| *c == mid).unwrap_or(false);
            if still_current {
                apply(&groups);
                log(format!("premade grupları güncellendi: {groups:?}"));
            }
        });
    }

    fn compute(&self, current: &str, puuids: &[String]) -> HashMap<String, u32> {
        let mut match_ids: Vec<String> = Vec::new();
        for p in puuids {
            for mid in self.get_history(p) {
                if mid != current && !match_ids.contains(&mid) {
                    match_ids.push(mid);
                }
            }
        }
        let mut parent: HashMap<String, String> =
            puuids.iter().map(|p| (p.clone(), p.clone())).collect();
        fn find(parent: &mut HashMap<String, String>, x: &str) -> String {
            let mut cur = x.to_string();
            loop {
                let p = parent.get(&cur).cloned().unwrap_or_else(|| cur.clone());
                if p == cur {
                    return cur;
                }
                let gp = parent.get(&p).cloned().unwrap_or_else(|| p.clone());
                parent.insert(cur.clone(), gp.clone());
                cur = gp;
            }
        }
        for mid in match_ids {
            let pm = self.get_party_map(&mid);
            if pm.is_empty() {
                continue;
            }
            let mut by_party: HashMap<String, Vec<String>> = HashMap::new();
            for p in puuids {
                if let Some(pid) = pm.get(p) {
                    by_party.entry(pid.clone()).or_default().push(p.clone());
                }
            }
            for members in by_party.values() {
                if members.len() >= 2 {
                    for other in &members[1..] {
                        let ra = find(&mut parent, &members[0]);
                        let rb = find(&mut parent, other);
                        if ra != rb {
                            parent.insert(ra, rb);
                        }
                    }
                }
            }
        }
        let mut comps: Vec<(String, Vec<String>)> = Vec::new();
        for p in puuids {
            let root = find(&mut parent, p);
            match comps.iter_mut().find(|(r, _)| *r == root) {
                Some((_, v)) => v.push(p.clone()),
                None => comps.push((root, vec![p.clone()])),
            }
        }
        let mut out = HashMap::new();
        let mut num = 0;
        for (_, members) in comps {
            if members.len() >= 2 {
                num += 1;
                for m in members {
                    out.insert(m, num);
                }
            }
        }
        out
    }

    fn get_history(&self, puuid: &str) -> Vec<String> {
        if let Some((ids, exp)) = self.history.lock().ok().and_then(|h| h.get(puuid).cloned()) {
            if Instant::now() < exp {
                return ids;
            }
        }
        let ep = format!("/match-history/v1/history/{puuid}?startIndex=0&endIndex={DEPTH}");
        let ids: Vec<String> = self
            .riot
            .fetch("pd", &ep, "get")
            .filter(|r| r.status == 200)
            .map(|r| {
                r.json["History"]
                    .as_array()
                    .cloned()
                    .unwrap_or_default()
                    .iter()
                    .filter_map(|h| h["MatchID"].as_str().map(String::from))
                    .take(DEPTH)
                    .collect()
            })
            .unwrap_or_default();
        if let Ok(mut h) = self.history.lock() {
            h.insert(
                puuid.to_string(),
                (ids.clone(), Instant::now() + Duration::from_secs(HISTORY_TTL)),
            );
        }
        ids
    }

    fn get_party_map(&self, match_id: &str) -> PartyMap {
        if let Some(m) = self
            .party_maps
            .lock()
            .ok()
            .and_then(|v| v.iter().find(|(k, _)| k == match_id).map(|(_, m)| m.clone()))
        {
            return m;
        }
        let ep = format!("/match-details/v1/matches/{match_id}");
        let mut pm = PartyMap::new();
        if let Some(r) = self.riot.fetch("pd", &ep, "get").filter(|r| r.status == 200) {
            for p in r.json["players"].as_array().cloned().unwrap_or_default() {
                let subject = [gs(&p, "subject"), gs(&p, "Subject")]
                    .into_iter()
                    .find(|s| !s.is_empty())
                    .unwrap_or_default();
                let party = [gs(&p, "partyId"), gs(&p, "PartyID")]
                    .into_iter()
                    .find(|s| !s.is_empty())
                    .unwrap_or_default();
                if !subject.is_empty() && !party.is_empty() {
                    pm.insert(subject, party);
                }
            }
        }
        if let Ok(mut v) = self.party_maps.lock() {
            v.push((match_id.to_string(), pm.clone()));
        }
        pm
    }

    fn save(&self) {
        let items: Vec<(String, PartyMap)> = match self.party_maps.lock() {
            Ok(v) => {
                let start = v.len().saturating_sub(DISK_MAX);
                v[start..].to_vec()
            }
            Err(_) => return,
        };
        let mut obj = serde_json::Map::new();
        for (k, m) in items {
            let inner: serde_json::Map<String, Value> =
                m.into_iter().map(|(a, b)| (a, Value::String(b))).collect();
            obj.insert(k, Value::Object(inner));
        }
        let path = cache_path();
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let tmp = path.with_extension("json.tmp");
        if std::fs::write(&tmp, Value::Object(obj).to_string()).is_ok() {
            let _ = std::fs::rename(&tmp, &path);
        }
    }
}
