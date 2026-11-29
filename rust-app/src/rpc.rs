//! Discord Rich Presence (rpc.py portu).

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use discord_rich_presence::activity::{Activity, Assets, Button, Timestamps};
use discord_rich_presence::{DiscordIpc, DiscordIpcClient};
use serde_json::Value;

use crate::consts::gamemode_name;
use crate::util::{log, now_secs};

const CLIENT_ID: &str = "1012402211134910546";

#[derive(Default, Clone)]
struct RpcData {
    agent: Option<String>,
    rank: Option<i64>,
    rank_name: Option<String>,
}

#[derive(Default)]
struct State {
    presence: Value,
    data: RpcData,
    lang: String,
    dirty: bool,
    last_loop_state: Option<String>,
    start_time: u64,
}

pub struct Rpc {
    state: Mutex<State>,
    maps: HashMap<String, String>,
    agents: HashMap<String, String>,
    enabled: AtomicBool,
}

#[derive(PartialEq, Clone, Debug)]
struct Payload {
    state: String,
    details: String,
    large_image: Option<String>,
    large_text: Option<String>,
    small_image: Option<String>,
    small_text: Option<String>,
    start: Option<i64>,
}

pub fn mode_i18n(mode: &str, lang: &str) -> String {
    let en = lang == "en";
    let t = |tr: &str, e: &str| if en { e.to_string() } else { tr.to_string() };
    match mode {
        "Dereceli" => t("Dereceli", "Competitive"),
        "Derecesiz" => t("Derecesiz", "Unrated"),
        "Tam Gaz" => t("Tam Gaz", "Swift Play"),
        "Spike'a Hücum" => t("Spike'a Hücum", "Spike Rush"),
        "Ölüm Maçı" => t("Ölüm Maçı", "Deathmatch"),
        "Tırmanış" => t("Tırmanış", "Escalation"),
        "Kopya" => t("Kopya", "Replication"),
        "Takımlı Ölüm Maçı" => t("Takımlı Ölüm Maçı", "Team Deathmatch"),
        "Kartopu Savaşı" => t("Kartopu Savaşı", "Snowball Fight"),
        "ARAM" => t("ARAM", "All Random"),
        "Yeni Harita" => t("Yeni Harita", "New Map"),
        "Özel" => t("Özel", "Custom"),
        "Custom" | "Custom Game" => t("Özel Oyun", "Custom Game"),
        other => other.to_string(),
    }
}

fn tr(lang: &str, key: &str) -> String {
    let en = lang == "en";
    match (key, en) {
        ("open_party", false) => "Açık Grup",
        ("open_party", true) => "Open Party",
        ("closed_party", false) => "Kapalı Grup",
        ("closed_party", true) => "Closed Party",
        ("lobby", false) => "Lobi",
        ("lobby", true) => "Lobby",
        ("in_party", false) => "Grupta",
        ("in_party", true) => "In a Party",
        ("agent_select", false) => "Ajan Seçimi",
        ("agent_select", true) => "Agent Select",
        ("in_range", false) => "Poligonda",
        ("in_range", true) => "in Range",
        _ => key,
    }
    .to_string()
}

fn num(v: &Value) -> i64 {
    v.as_i64().unwrap_or(0)
}

impl Rpc {
    pub fn start(
        maps: HashMap<String, String>,
        agents: HashMap<String, String>,
        lang: &str,
        enabled: bool,
    ) -> Arc<Rpc> {
        let rpc = Arc::new(Rpc {
            state: Mutex::new(State {
                lang: lang.to_string(),
                start_time: now_secs(),
                presence: Value::Null,
                ..Default::default()
            }),
            maps,
            agents,
            enabled: AtomicBool::new(enabled),
        });
        let r = rpc.clone();
        std::thread::spawn(move || r.run());
        rpc
    }

    pub fn set_rpc(&self, presence: Value) {
        if let Ok(mut s) = self.state.lock() {
            if s.presence != presence {
                s.presence = presence;
                s.dirty = true;
            }
        }
    }

    pub fn set_agent(&self, agent_uuid: &str) {
        if let Ok(mut s) = self.state.lock() {
            s.data.agent = Some(agent_uuid.to_string());
            s.dirty = true;
        }
    }

    pub fn set_rank(&self, rank: i64, rank_name: String) {
        if let Ok(mut s) = self.state.lock() {
            s.data.rank = Some(rank);
            s.data.rank_name = Some(rank_name);
            s.dirty = true;
        }
    }

    pub fn set_enabled(&self, on: bool) {
        self.enabled.store(on, Ordering::Relaxed);
    }

    pub fn set_lang(&self, lang: &str) {
        if let Ok(mut s) = self.state.lock() {
            if s.lang != lang {
                s.lang = lang.to_string();
                s.dirty = true;
            }
        }
    }

    fn run(&self) {
        let mut backoff = 1.0f64;
        let mut client: Option<DiscordIpcClient> = None;
        let mut last: Option<Payload> = None;
        loop {
            std::thread::sleep(Duration::from_secs(1));
            if !self.enabled.load(Ordering::Relaxed) {
                // Ayarlardan kapatıldı: Discord'daki durumu temizle, bağlantıyı bırak.
                if let Some(mut c) = client.take() {
                    let _ = c.clear_activity();
                    let _ = c.close();
                    log("RPC: kapatıldı");
                }
                last = None;
                if let Ok(mut s) = self.state.lock() {
                    s.dirty = true;
                }
                continue;
            }
            if client.is_none() {
                let mut c = DiscordIpcClient::new(CLIENT_ID);
                match c.connect() {
                    Ok(_) => {
                        log("RPC: Discord'a bağlanıldı");
                        client = Some(c);
                        backoff = 1.0;
                        last = None;
                        if let Ok(mut s) = self.state.lock() {
                            s.dirty = true;
                        }
                    }
                    Err(_) => {
                        std::thread::sleep(Duration::from_secs_f64(backoff));
                        backoff = (backoff * 2.0).min(30.0);
                        continue;
                    }
                }
            }
            let payload = {
                let Ok(mut s) = self.state.lock() else { continue };
                if !s.dirty {
                    continue;
                }
                s.dirty = false;
                self.build(&mut s)
            };
            let Some(p) = payload else { continue };
            if last.as_ref() == Some(&p) {
                continue;
            }
            let Some(c) = client.as_mut() else { continue };
            let mut assets = Assets::new();
            if let Some(i) = &p.large_image {
                assets = assets.large_image(i);
            }
            if let Some(t) = &p.large_text {
                assets = assets.large_text(t);
            }
            if let Some(i) = &p.small_image {
                assets = assets.small_image(i);
            }
            if let Some(t) = &p.small_text {
                assets = assets.small_text(t);
            }
            let mut act = Activity::new()
                .state(&p.state)
                .details(&p.details)
                .assets(assets)
                .buttons(vec![Button::new("👀👀", "https://discord.gg/jbknGqMrN9")]);
            if let Some(st) = p.start {
                act = act.timestamps(Timestamps::new().start(st));
            }
            match c.set_activity(act) {
                Ok(_) => last = Some(p),
                Err(e) => {
                    log(format!("RPC: bağlantı koptu: {e}"));
                    let _ = c.close();
                    client = None;
                    std::thread::sleep(Duration::from_secs_f64(backoff));
                    backoff = (backoff * 2.0).min(30.0);
                }
            }
            std::thread::sleep(Duration::from_secs(1));
        }
    }

    fn build(&self, s: &mut State) -> Option<Payload> {
        let p = s.presence.clone();
        if p.is_null() || p["isValid"].as_bool() != Some(true) {
            return None;
        }
        let lang = s.lang.clone();
        let (session, match_map, party_size, max_party, access, party_state);
        if p.get("matchPresenceData").is_some() {
            let m = &p["matchPresenceData"];
            let pd = &p["partyPresenceData"];
            session = m["sessionLoopState"].as_str().unwrap_or("").to_string();
            match_map = m["matchMap"].as_str().unwrap_or("").to_lowercase();
            party_size = num(&pd["partySize"]);
            max_party = num(&pd["maxPartySize"]);
            access = pd["partyAccessibility"].as_str().unwrap_or("").to_string();
            party_state = pd["partyState"].as_str().unwrap_or("").to_string();
        } else if p.get("sessionLoopState").is_some() {
            session = p["sessionLoopState"].as_str().unwrap_or("").to_string();
            match_map = p["matchMap"].as_str().unwrap_or("").to_lowercase();
            party_size = num(&p["partySize"]);
            max_party = num(&p["maxPartySize"]);
            access = p["partyAccessibility"].as_str().unwrap_or("").to_string();
            party_state = p["partyState"].as_str().unwrap_or("").to_string();
        } else {
            return None;
        }
        if session.is_empty() {
            return None;
        }
        if s.last_loop_state.as_deref() != Some(&session) {
            s.start_time = now_secs();
            s.last_loop_state = Some(session.clone());
        }
        let custom = p["provisioningFlow"].as_str() == Some("CustomGame");
        let mode_of = |is_custom: bool| {
            let m = if is_custom {
                Some("Custom Game".to_string())
            } else {
                gamemode_name(p["queueId"].as_str())
            };
            m.map(|m| mode_i18n(&m, &lang)).unwrap_or_default()
        };
        let rank_s = s.data.rank.map(|r| r.to_string());
        let in_party = format!("{} ({} / {})", tr(&lang, "in_party"), party_size, max_party);

        match session.as_str() {
            "INGAME" => {
                let mut agent_img = None;
                let mut agent = None;
                if let Some(a) = s.data.agent.as_deref().filter(|a| !a.is_empty()) {
                    if let Some(n) = self.agents.get(&a.to_lowercase()) {
                        agent_img = Some(n.to_lowercase().replace('/', ""));
                        agent = Some(n.clone());
                    }
                }
                let mode = mode_of(custom);
                let ally = p["partyOwnerMatchScoreAllyTeam"].clone();
                let enemy = p["partyOwnerMatchScoreEnemyTeam"].clone();
                let mut details = format!("{mode} // {ally} - {enemy}");
                let map_text = self.maps.get(&match_map).cloned();
                let map_image;
                if map_text.as_deref() == Some("The Range") {
                    map_image = Some("splash_range_square".to_string());
                    details = tr(&lang, "in_range");
                    agent_img = rank_s.clone();
                    agent = s.data.rank_name.clone();
                } else {
                    map_image = map_text.as_ref().map(|m| format!("splash_{m}_square").to_lowercase());
                }
                Some(Payload {
                    state: in_party,
                    details,
                    large_image: map_image,
                    large_text: map_text,
                    small_image: agent_img,
                    small_text: agent,
                    start: Some(s.start_time as i64),
                })
            }
            "MENUS" => {
                let idle = p["isIdle"].as_bool().unwrap_or(false);
                let party = if access == "OPEN" { tr(&lang, "open_party") } else { tr(&lang, "closed_party") };
                let mode = mode_of(party_state == "CUSTOM_GAME_SETUP");
                Some(Payload {
                    state: format!("{party} ({party_size} / {max_party})"),
                    details: format!(" {} - {}", tr(&lang, "lobby"), mode),
                    large_image: Some(if idle { "game_icon_yellow" } else { "game_icon" }.into()),
                    large_text: Some("VALORANT".into()),
                    small_image: rank_s,
                    small_text: s.data.rank_name.clone(),
                    start: None,
                })
            }
            "PREGAME" => {
                let mode = mode_of(custom || party_state == "CUSTOM_GAME_SETUP");
                let map_text = self.maps.get(&match_map).cloned();
                Some(Payload {
                    state: in_party,
                    details: format!("{} - {}", tr(&lang, "agent_select"), mode),
                    large_image: map_text.as_ref().map(|m| format!("splash_{m}_square").to_lowercase()),
                    large_text: map_text,
                    small_image: rank_s,
                    small_text: s.data.rank_name.clone(),
                    start: None,
                })
            }
            _ => None,
        }
    }
}
