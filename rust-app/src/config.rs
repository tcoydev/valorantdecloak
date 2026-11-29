use serde_json::{json, Value};

use crate::consts::HENRIK_PLACEHOLDER;
use crate::util::log;

#[derive(Clone, Debug, PartialEq)]
pub struct Config {
    pub henrik_key: String,
    pub peak_rank_act: bool,
    pub discord_rpc: bool,
    pub lang: String,
    /// Paneli yerel ağda (telefon vb.) tarayıcıdan açılabilir yapar.
    pub lan_panel: bool,
    pub port: u16,
}

fn default_json() -> Value {
    json!({
        "port": 1100,
        "henrikdev_api_key": "",
        "lang": "tr",
        "flags": { "peak_rank_act": true, "discord_rpc": true, "lan_panel": false }
    })
}

fn read_file() -> Option<Value> {
    std::fs::read_to_string("config.json")
        .ok()
        .and_then(|t| serde_json::from_str::<Value>(&t).ok())
        .filter(|v| v.is_object())
}

impl Config {
    pub fn load() -> Config {
        let defaults = default_json();
        let mut cfg = defaults.clone();
        match read_file() {
            Some(Value::Object(user)) => {
                let mut missing = false;
                if let (Some(obj), Some(d)) = (cfg.as_object_mut(), defaults.as_object()) {
                    missing = d.keys().any(|k| !user.contains_key(k));
                    for (k, v) in user {
                        obj.insert(k, v);
                    }
                }
                // flags içindeki yeni anahtarları da tamamla.
                for (k, v) in defaults["flags"].as_object().cloned().unwrap_or_default() {
                    if cfg["flags"].get(&k).is_none() {
                        if let Some(f) = cfg["flags"].as_object_mut() {
                            f.insert(k, v);
                            missing = true;
                        }
                    }
                }
                if missing {
                    log("config.json eksik anahtarlar tamamlandı");
                    Self::write(&cfg);
                }
            }
            _ => {
                log("config.json yok ya da geçersiz, varsayılan yazılıyor");
                Self::write(&cfg);
            }
        }
        Self::from_json(&cfg)
    }

    fn write(v: &Value) {
        if let Ok(s) = serde_json::to_string_pretty(v) {
            let _ = std::fs::write("config.json", s);
        }
    }

    fn from_json(v: &Value) -> Config {
        let key = v["henrikdev_api_key"].as_str().unwrap_or("").trim().to_string();
        let key = if key == HENRIK_PLACEHOLDER { String::new() } else { key };
        let flag = |k: &str, d: bool| v["flags"][k].as_bool().unwrap_or(d);
        Config {
            henrik_key: key,
            peak_rank_act: flag("peak_rank_act", true),
            discord_rpc: flag("discord_rpc", true),
            lan_panel: flag("lan_panel", false),
            lang: v["lang"].as_str().unwrap_or("tr").to_string(),
            port: v["port"].as_u64().and_then(|p| u16::try_from(p).ok()).filter(|p| *p > 0).unwrap_or(1100),
        }
    }

    /// Ayarları config.json'a yazar; dosyadaki diğer anahtarlara dokunmaz.
    pub fn save(&self) {
        let mut v = read_file().unwrap_or_else(default_json);
        v["henrikdev_api_key"] = json!(self.henrik_key);
        v["lang"] = json!(self.lang);
        v["port"] = json!(self.port);
        if !v["flags"].is_object() {
            v["flags"] = json!({});
        }
        v["flags"]["peak_rank_act"] = json!(self.peak_rank_act);
        v["flags"]["discord_rpc"] = json!(self.discord_rpc);
        v["flags"]["lan_panel"] = json!(self.lan_panel);
        if let Some(o) = v.as_object_mut() {
            o.remove("weapon");
            o.remove("cooldown");
        }
        Self::write(&v);
    }
}
