//! Oyuncu isimleri ve Henrik ile gizli isim / level çözümü (names.py portu).

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde_json::{json, Value};

use crate::consts::HIDDEN_NAME;
use crate::riot::{http_client, Riot};
use crate::util::log;

const RETRY_COOLDOWN: u64 = 30;
const ACCOUNT_TTL: u64 = 3600;

pub struct Names {
    riot: Arc<Riot>,
    key: Mutex<String>,
    http: reqwest::blocking::Client,
    names: Mutex<HashMap<String, String>>,
    accounts: Mutex<HashMap<String, (Value, Instant)>>,
    retry_after: Mutex<HashMap<String, Instant>>,
}

pub fn is_placeholder(name: Option<&str>) -> bool {
    match name {
        None => true,
        Some(n) => n.is_empty() || n == HIDDEN_NAME,
    }
}

impl Names {
    pub fn new(riot: Arc<Riot>, key: String) -> Names {
        Names {
            riot,
            key: Mutex::new(key),
            http: http_client(false, 10),
            names: Mutex::new(HashMap::new()),
            accounts: Mutex::new(HashMap::new()),
            retry_after: Mutex::new(HashMap::new()),
        }
    }

    fn key(&self) -> String {
        self.key.lock().map(|k| k.clone()).unwrap_or_default()
    }

    pub fn has_api_key(&self) -> bool {
        !self.key().is_empty()
    }

    /// Ayarlardan yeni anahtar geldiğinde çağrılır.
    pub fn set_key(&self, key: &str) {
        if let Ok(mut k) = self.key.lock() {
            if *k != key {
                *k = key.to_string();
                if let Ok(mut r) = self.retry_after.lock() {
                    r.clear();
                }
            }
        }
    }

    fn account(&self, puuid: &str) -> Option<Value> {
        let now = Instant::now();
        if let Ok(a) = self.accounts.lock() {
            if let Some((v, exp)) = a.get(puuid) {
                if now < *exp {
                    return Some(v.clone());
                }
            }
        }
        let key = self.key();
        if key.is_empty() {
            return None;
        }
        if let Ok(r) = self.retry_after.lock() {
            if let Some(t) = r.get(puuid) {
                if now < *t {
                    return None;
                }
            }
        }
        let url = format!("https://api.henrikdev.xyz/valorant/v1/by-puuid/account/{puuid}");
        match self.http.get(&url).header("Authorization", &key).send() {
            Ok(r) if r.status().as_u16() == 200 => {
                if let Ok(v) = r.json::<Value>() {
                    let data = v["data"].clone();
                    if data.is_object() && !data.as_object().map(|o| o.is_empty()).unwrap_or(true) {
                        if let Ok(mut a) = self.accounts.lock() {
                            a.insert(
                                puuid.to_string(),
                                (data.clone(), Instant::now() + Duration::from_secs(ACCOUNT_TTL)),
                            );
                        }
                        if let Ok(mut r) = self.retry_after.lock() {
                            r.remove(puuid);
                        }
                        return Some(data);
                    }
                }
            }
            Ok(r) => log(format!("henrik hesap hata kodu {}: {puuid}", r.status())),
            Err(e) => log(format!("henrik hesap hatası: {e}")),
        }
        if let Ok(mut r) = self.retry_after.lock() {
            r.insert(puuid.to_string(), Instant::now() + Duration::from_secs(RETRY_COOLDOWN));
        }
        None
    }

    fn account_name(acc: &Value) -> Option<String> {
        let name = acc["name"].as_str().unwrap_or("");
        let tag = acc["tag"].as_str().unwrap_or("");
        if name.is_empty() {
            None
        } else if tag.is_empty() {
            Some(name.to_string())
        } else {
            Some(format!("{name}#{tag}"))
        }
    }

    pub fn cached_name(&self, puuid: &str) -> Option<String> {
        self.names.lock().ok()?.get(puuid).cloned()
    }

    pub fn resolve_hidden(&self, puuid: &str) -> String {
        if let Some(n) = self.cached_name(puuid) {
            return n;
        }
        if let Some(n) = self.account(puuid).as_ref().and_then(Self::account_name) {
            if let Ok(mut m) = self.names.lock() {
                m.insert(puuid.to_string(), n.clone());
            }
            return n;
        }
        HIDDEN_NAME.to_string()
    }

    pub fn cached_level(&self, puuid: &str) -> Option<i64> {
        let a = self.accounts.lock().ok()?;
        let (v, exp) = a.get(puuid)?;
        if Instant::now() < *exp { v["account_level"].as_i64() } else { None }
    }

    pub fn resolve_level(&self, puuid: &str) -> Option<i64> {
        self.account(puuid)?["account_level"].as_i64()
    }

    /// Riot name-service ile hızlı isim çözümü; gizliler önbellek ya da "Gizli".
    pub fn get_names_fast(&self, puuids: &[String]) -> HashMap<String, String> {
        let mut found: HashMap<String, String> = HashMap::new();
        let url = format!("{}/name-service/v2/players", self.riot.pd_url);
        if let Some(r) = self.riot.put_json(&url, &json!(puuids)) {
            if r.status == 200 {
                for p in r.json.as_array().cloned().unwrap_or_default() {
                    let subj = p["Subject"].as_str().unwrap_or("");
                    if subj.is_empty() {
                        continue;
                    }
                    let name = format!(
                        "{}#{}",
                        p["GameName"].as_str().unwrap_or(""),
                        p["TagLine"].as_str().unwrap_or("")
                    );
                    if name != "#" {
                        found.insert(subj.to_string(), name);
                    }
                }
            }
        }
        puuids
            .iter()
            .map(|p| {
                let n = found
                    .get(p)
                    .cloned()
                    .or_else(|| self.cached_name(p))
                    .unwrap_or_else(|| HIDDEN_NAME.to_string());
                (p.clone(), n)
            })
            .collect()
    }
}
