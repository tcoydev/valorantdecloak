//! valorant-api.com statik verileri ve Riot content (sezon) verisi.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, OnceLock};

use serde_json::Value;

use crate::riot::{http_client, Riot};
use crate::util::{cache_dir, log};

pub struct ValApi {
    http: reqwest::blocking::Client,
    cache: Mutex<HashMap<String, Arc<Value>>>,
    /// valorant-api veri sürümü (None: henüz sorulmadı, Some(None): alınamadı).
    version: OnceLock<Option<String>>,
}

fn api_cache_path(endpoint: &str) -> PathBuf {
    let safe: String = endpoint
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '-' { c } else { '_' })
        .collect();
    cache_dir("api").join(format!("{safe}.json"))
}

impl ValApi {
    pub fn new() -> ValApi {
        ValApi {
            http: http_client(false, 15),
            cache: Mutex::new(HashMap::new()),
            version: OnceLock::new(),
        }
    }

    fn remote_version(&self) -> Option<String> {
        self.version
            .get_or_init(|| {
                let r = self
                    .http
                    .get("https://valorant-api.com/v1/version")
                    .timeout(std::time::Duration::from_secs(5))
                    .send()
                    .and_then(|r| r.json::<Value>())
                    .ok()?;
                let d = &r["data"];
                let v = format!(
                    "{}|{}",
                    d["manifestId"].as_str().unwrap_or(""),
                    d["buildDate"].as_str().unwrap_or("")
                );
                log(format!("valorant-api sürümü: {v}"));
                Some(v)
            })
            .clone()
    }

    fn read_disk(endpoint: &str) -> Option<(String, Value)> {
        let text = std::fs::read_to_string(api_cache_path(endpoint)).ok()?;
        let mut v: Value = serde_json::from_str(&text).ok()?;
        let ver = v["version"].as_str().unwrap_or("").to_string();
        let body = v.get_mut("body")?.take();
        if body["data"].is_null() {
            return None;
        }
        Some((ver, body))
    }

    fn write_disk(endpoint: &str, version: &str, body: &Value) {
        let wrapped = serde_json::json!({ "version": version, "body": body });
        if let Ok(s) = serde_json::to_string(&wrapped) {
            let path = api_cache_path(endpoint);
            let tmp = path.with_extension("tmp");
            if std::fs::write(&tmp, s).is_ok() {
                let _ = std::fs::rename(&tmp, &path);
            }
        }
    }

    /// `https://valorant-api.com/v1/{endpoint}` (bellek + disk önbellekli, tüm JSON).
    ///
    /// Disk kopyası valorant-api sürümü değişmedikçe kullanılır; internet yoksa
    /// eski kopya da kabul edilir.
    pub fn get(&self, endpoint: &str) -> Arc<Value> {
        if let Ok(c) = self.cache.lock() {
            if let Some(v) = c.get(endpoint) {
                return v.clone();
            }
        }
        let disk = Self::read_disk(endpoint);
        let remote = self.remote_version();
        let fresh = match (&disk, &remote) {
            (Some((dv, _)), Some(rv)) => dv == rv,
            _ => false,
        };
        let out = if fresh {
            disk.map(|d| d.1).unwrap_or(Value::Null)
        } else {
            let url = format!("https://valorant-api.com/v1/{endpoint}");
            let mut fetched = None;
            for _ in 0..3 {
                match self.http.get(&url).send().and_then(|r| r.json::<Value>()) {
                    Ok(v) if !v["data"].is_null() => {
                        fetched = Some(v);
                        break;
                    }
                    Ok(_) => log(format!("valorant-api {endpoint}: boş yanıt")),
                    Err(e) => log(format!("valorant-api {endpoint} hata: {e}")),
                }
            }
            match fetched {
                Some(v) => {
                    Self::write_disk(endpoint, remote.as_deref().unwrap_or(""), &v);
                    v
                }
                None => {
                    if disk.is_some() {
                        log(format!("valorant-api {endpoint}: disk kopyası kullanılıyor"));
                    }
                    disk.map(|d| d.1).unwrap_or(Value::Null)
                }
            }
        };
        let arc = Arc::new(out);
        if !arc["data"].is_null() {
            if let Ok(mut c) = self.cache.lock() {
                c.insert(endpoint.to_string(), arc.clone());
            }
        }
        arc
    }

    pub fn prewarm(self: &Arc<Self>) {
        let me = self.clone();
        std::thread::spawn(move || {
            for e in ["weapons", "buddies", "sprays", "agents", "playertitles", "playercards"] {
                me.get(e);
            }
        });
    }

    /// uuid(lowercase) -> (displayName, displayIcon)
    pub fn agents(&self) -> HashMap<String, (String, Option<String>)> {
        let v = self.get("agents?isPlayableCharacter=true");
        let mut out = HashMap::new();
        for a in v["data"].as_array().cloned().unwrap_or_default() {
            if let (Some(u), Some(n)) = (a["uuid"].as_str(), a["displayName"].as_str()) {
                out.insert(
                    u.to_lowercase(),
                    (n.to_string(), a["displayIcon"].as_str().map(String::from)),
                );
            }
        }
        out
    }

    /// mapUrl(lowercase) -> (name, splash)
    pub fn maps(&self) -> HashMap<String, (String, Option<String>)> {
        let v = self.get("maps");
        let mut out = HashMap::new();
        for m in v["data"].as_array().cloned().unwrap_or_default() {
            if let (Some(u), Some(n)) = (m["mapUrl"].as_str(), m["displayName"].as_str()) {
                out.insert(
                    u.to_lowercase(),
                    (n.to_string(), m["splash"].as_str().map(String::from)),
                );
            }
        }
        out
    }

    /// Rank numarası -> küçük ikon URL'i (en son rekabetçi tier seti).
    pub fn tier_icons(&self) -> HashMap<i64, String> {
        let v = self.get("competitivetiers");
        let mut out = HashMap::new();
        if let Some(last) = v["data"].as_array().and_then(|a| a.last()) {
            for t in last["tiers"].as_array().cloned().unwrap_or_default() {
                if let (Some(n), Some(i)) = (t["tier"].as_i64(), t["smallIcon"].as_str()) {
                    out.insert(n, i.to_string());
                }
            }
        }
        out
    }
}

pub struct Content {
    pub seasons: Vec<Value>,
}

impl Content {
    pub fn fetch(riot: &Riot) -> Content {
        let url = format!("https://shared.{}.a.pvp.net/content-service/v3/content", riot.region);
        let seasons = riot
            .fetch("custom", &url, "get")
            .map(|r| r.json["Seasons"].as_array().cloned().unwrap_or_default())
            .unwrap_or_default();
        Content { seasons }
    }

    pub fn latest_season_id(&self) -> String {
        for s in &self.seasons {
            if s["IsActive"].as_bool() == Some(true) && s["Type"].as_str() == Some("act") {
                return s["ID"].as_str().unwrap_or("").to_string();
            }
        }
        String::new()
    }

    /// (act, episode) metinleri; python get_act_episode_from_act_id portu.
    pub fn act_episode(&self, act_id: &str) -> (Option<String>, Option<String>) {
        let mut act = None;
        let mut episode_out = None;
        let mut act_found = false;
        let mut episode = match self.seasons.first() {
            Some(e) => e,
            None => return (None, None),
        };
        for s in &self.seasons {
            if s["ID"].as_str().unwrap_or("").eq_ignore_ascii_case(act_id) {
                if let Some(n) = parse_season_number(s["Name"].as_str().unwrap_or("")) {
                    act = Some(n);
                }
                act_found = true;
            }
            if act_found && s["Type"].as_str() == Some("episode") {
                if let Some(n) = parse_season_number(episode["Name"].as_str().unwrap_or("")) {
                    episode_out = Some(n);
                }
                break;
            }
            if s["Type"].as_str() == Some("episode") {
                episode = s;
            }
        }
        (act, episode_out)
    }
}

fn roman_to_int(r: &str) -> Option<i64> {
    let mut total = 0;
    let mut prev = 0;
    for c in r.to_uppercase().chars().rev() {
        let v = match c {
            'I' => 1,
            'V' => 5,
            'X' => 10,
            'L' => 50,
            'C' => 100,
            _ => return None,
        };
        if v < prev {
            total -= v;
        } else {
            total += v;
        }
        prev = v;
    }
    Some(total)
}

fn parse_season_number(name: &str) -> Option<String> {
    let last = name.split_whitespace().last()?;
    let has_letter = last.chars().any(|c| c.is_alphabetic());
    let has_num = last.chars().any(|c| c.is_ascii_digit());
    if has_letter && has_num {
        return Some(last.to_lowercase());
    }
    if name.starts_with("EPISODE") {
        return last
            .parse::<i64>()
            .ok()
            .or_else(|| roman_to_int(last))
            .map(|n| n.to_string());
    }
    if name.starts_with("ACT") {
        return roman_to_int(last)
            .or_else(|| last.parse::<i64>().ok())
            .map(|n| n.to_string());
    }
    None
}
