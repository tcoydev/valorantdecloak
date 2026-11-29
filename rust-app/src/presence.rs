//! Presence (chat/v4) çözümleme, parti ve oyun durumu (presences.py + states/ portu).

use base64::Engine;
use serde_json::{json, Value};

use crate::riot::Riot;
use crate::util::{log, sleep};

pub fn get_presences(riot: &Riot) -> Option<Vec<Value>> {
    let v = riot.local("/chat/v4/presences")?;
    Some(v["presences"].as_array().cloned().unwrap_or_default())
}

fn decode(private: &str) -> Option<Value> {
    if private.is_empty() {
        return None;
    }
    let bytes = base64::engine::general_purpose::STANDARD.decode(private).ok()?;
    serde_json::from_slice(&bytes).ok()
}

/// Kendi presence'ımız (çözülmüş).
pub fn private_presence(presences: &[Value], puuid: &str) -> Option<Value> {
    for p in presences {
        if p["puuid"].as_str() == Some(puuid) {
            if !p["championId"].is_null() || p["product"].as_str() == Some("league_of_legends") {
                return None;
            }
            return decode(p["private"].as_str().unwrap_or(""));
        }
    }
    None
}

pub fn game_state(private: &Value) -> Option<String> {
    private["matchPresenceData"]["sessionLoopState"]
        .as_str()
        .or_else(|| private["sessionLoopState"].as_str())
        .map(String::from)
}

pub fn party_state(private: &Value) -> String {
    private["partyPresenceData"]["partyState"]
        .as_str()
        .or_else(|| private["partyState"].as_str())
        .unwrap_or("")
        .to_string()
}

/// Presence'tan parti verisi: (valid, partyId, partySize, accountLevel, playerCardId).
struct PartyInfo {
    party_id: String,
    party_size: i64,
    level: i64,
    card: String,
}

fn party_info(private_b64: &str) -> Option<PartyInfo> {
    if private_b64.contains('{') || private_b64.is_empty() {
        return None;
    }
    let d = decode(private_b64)?;
    if d["isValid"].as_bool() != Some(true) {
        return None;
    }
    if d.get("partyPresenceData").is_some() {
        Some(PartyInfo {
            party_id: d["partyPresenceData"]["partyId"].as_str().unwrap_or("").into(),
            party_size: d["partyPresenceData"]["partySize"].as_i64().unwrap_or(0),
            level: d["playerPresenceData"]["accountLevel"].as_i64().unwrap_or(0),
            card: d["playerPresenceData"]["playerCardId"].as_str().unwrap_or("").into(),
        })
    } else if d.get("partyId").is_some() {
        Some(PartyInfo {
            party_id: d["partyId"].as_str().unwrap_or("").into(),
            party_size: d["partySize"].as_i64().unwrap_or(0),
            level: d["accountLevel"].as_i64().unwrap_or(0),
            card: d["playerCardId"].as_str().unwrap_or("").into(),
        })
    } else {
        log("HATA: bilinmeyen presence yapısı (party_info)");
        None
    }
}

/// partyId -> [puuid]; yalnızca 2+ kişilik partiler.
pub fn party_json(game_puuids: &[String], presences: &[Value]) -> Vec<(String, Vec<String>)> {
    let mut parties: Vec<(String, Vec<String>)> = Vec::new();
    for p in presences {
        let puuid = p["puuid"].as_str().unwrap_or("");
        if !game_puuids.iter().any(|g| g == puuid) {
            continue;
        }
        let Some(info) = party_info(p["private"].as_str().unwrap_or("")) else { continue };
        if info.party_size > 1 {
            match parties.iter_mut().find(|(id, _)| *id == info.party_id) {
                Some((_, v)) => v.push(puuid.to_string()),
                None => parties.push((info.party_id, vec![puuid.to_string()])),
            }
        }
    }
    parties.retain(|(_, v)| v.len() > 1);
    parties
}

/// Menüdeki parti üyeleri, Riot'un oyuncu şekline benzer Value olarak.
pub fn party_members(self_puuid: &str, presences: &[Value]) -> Vec<Value> {
    let mut res = Vec::new();
    let mut party_id = String::new();
    let mk = |puuid: &str, i: &PartyInfo| {
        json!({"Subject": puuid, "PlayerIdentity": {"AccountLevel": i.level, "PlayerCardID": i.card}})
    };
    for p in presences {
        if p["puuid"].as_str() == Some(self_puuid) {
            if let Some(i) = party_info(p["private"].as_str().unwrap_or("")) {
                party_id = i.party_id.clone();
                res.push(mk(self_puuid, &i));
            }
        }
    }
    for p in presences {
        let puuid = p["puuid"].as_str().unwrap_or("");
        if puuid == self_puuid {
            continue;
        }
        if let Some(i) = party_info(p["private"].as_str().unwrap_or("")) {
            if i.party_id == party_id {
                res.push(mk(puuid, &i));
            }
        }
    }
    res
}

/// Tüm oyuncuların presence'ı görünene kadar en fazla `timeout` sn bekler.
pub fn wait_for_presence(riot: &Riot, puuids: &[String], timeout: f64) {
    let start = std::time::Instant::now();
    loop {
        let text = get_presences(riot).map(|p| Value::Array(p).to_string()).unwrap_or_default();
        if puuids.iter().all(|p| text.contains(p.as_str())) {
            return;
        }
        if start.elapsed().as_secs_f64() >= timeout {
            return;
        }
        sleep(0.25);
    }
}

// ---- core-game / pre-game ----

pub fn coregame_match_id(riot: &Riot) -> Option<String> {
    for attempt in 0..2 {
        let r = riot.fetch("glz", &format!("/core-game/v1/players/{}", riot.puuid()), "get")?;
        if r.json["errorCode"].as_str() == Some("RESOURCE_NOT_FOUND") {
            return None;
        }
        if let Some(id) = r.json["MatchID"].as_str() {
            return Some(id.to_string());
        }
        if attempt == 0 {
            sleep(2.0);
        }
    }
    None
}

pub fn coregame_stats(riot: &Riot) -> Option<(String, Value)> {
    let id = coregame_match_id(riot)?;
    let r = riot.fetch("glz", &format!("/core-game/v1/matches/{id}"), "get")?;
    Some((id, r.json))
}

pub fn pregame_stats(riot: &Riot) -> Option<(String, Value)> {
    let r = riot.fetch("glz", &format!("/pregame/v1/players/{}", riot.puuid()), "get")?;
    if r.json["errorCode"].as_str() == Some("RESOURCE_NOT_FOUND") {
        return None;
    }
    let id = r.json["MatchID"].as_str()?.to_string();
    let m = riot.fetch("glz", &format!("/pregame/v1/matches/{id}"), "get")?;
    Some((id, m.json))
}
