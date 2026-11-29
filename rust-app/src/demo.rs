//! `--demo`: VALORANT açık olmadan arayüzü örnek verilerle gösterir.

use std::sync::Arc;

use serde_json::Value;

use crate::data::ValApi;
use crate::model::{Heartbeat, Player, Shared, Spray, Weapon};
use crate::util::log;

struct Row {
    name: &'static str,
    agent: &'static str,
    rank: i64,
    rr: i64,
    peak: i64,
    act: &'static str,
    kd: Option<f64>,
    hs: Option<i64>,
    level: i64,
    party: u32,
    predicted: u32,
    ready: bool,
}

const BLUE: [Row; 5] = [
    Row { name: "tcoy#TR1", agent: "Jett", rank: 21, rr: 47, peak: 22, act: "e9a2", kd: Some(1.32), hs: Some(24), level: 214, party: 1, predicted: 0, ready: true },
    Row { name: "Selin#9921", agent: "Sage", rank: 20, rr: 12, peak: 21, act: "e8a3", kd: Some(0.94), hs: Some(18), level: 87, party: 1, predicted: 0, ready: true },
    Row { name: "Gizli", agent: "Omen", rank: 18, rr: 80, peak: 19, act: "e9a1", kd: Some(1.08), hs: Some(21), level: 0, party: 0, predicted: 0, ready: true },
    Row { name: "Kerem#TUR", agent: "Sova", rank: 19, rr: 33, peak: 20, act: "e7a2", kd: Some(0.81), hs: Some(15), level: 143, party: 0, predicted: 1, ready: true },
    Row { name: "Ayşe#4242", agent: "Reyna", rank: 17, rr: 5, peak: 18, act: "e9a2", kd: None, hs: None, level: 56, party: 0, predicted: 1, ready: false },
];

const RED: [Row; 5] = [
    Row { name: "Mert#BLZ", agent: "Phoenix", rank: 22, rr: 71, peak: 24, act: "e8a1", kd: Some(1.55), hs: Some(31), level: 301, party: 2, predicted: 0, ready: true },
    Row { name: "Deniz#1337", agent: "Killjoy", rank: 22, rr: 40, peak: 23, act: "e9a1", kd: Some(1.11), hs: Some(22), level: 178, party: 2, predicted: 0, ready: true },
    Row { name: "Cem#ZZZ", agent: "Viper", rank: 21, rr: 9, peak: 22, act: "e6a3", kd: Some(0.97), hs: Some(19), level: 99, party: 0, predicted: 0, ready: true },
    Row { name: "Elif#2025", agent: "Cypher", rank: 0, rr: 0, peak: 3, act: "e9a2", kd: Some(0.62), hs: Some(12), level: 23, party: 0, predicted: 0, ready: true },
    Row { name: "Yiğit#0007", agent: "Raze", rank: 25, rr: 63, peak: 26, act: "e9a2", kd: Some(1.84), hs: Some(35), level: 412, party: 0, predicted: 0, ready: true },
];

fn skin_icon(weapon: &Value, pick: usize) -> Option<String> {
    let skins = weapon["skins"].as_array()?;
    let with_icon: Vec<&Value> = skins.iter().filter(|s| s["displayIcon"].is_string()).collect();
    let s = with_icon.get(pick % with_icon.len().max(1)).copied()?;
    s["chromas"][0]["fullRender"]
        .as_str()
        .or_else(|| s["displayIcon"].as_str())
        .map(String::from)
}

pub fn run(shared: Arc<Shared>) {
    shared.set_status("Demo verisi yükleniyor...");
    let val = ValApi::new();
    let agents = val.agents();
    let maps = val.maps();
    let tiers = val.tier_icons();
    let weapons = val.get("weapons");
    let buddies = val.get("buddies");
    let cards = val.get("playercards");
    let sprays = val.get("sprays");
    let titles = val.get("playertitles");
    log("demo: valorant-api verisi alındı");

    if let Ok(mut t) = shared.tier_icons.lock() {
        *t = tiers;
    }

    let map = maps
        .values()
        .find(|(n, _)| n == "Ascent")
        .or_else(|| maps.values().next())
        .cloned();

    let card_list: Vec<String> = cards["data"]
        .as_array()
        .cloned()
        .unwrap_or_default()
        .iter()
        .filter_map(|c| c["uuid"].as_str().map(String::from))
        .take(40)
        .collect();
    let buddy_list: Vec<String> = buddies["data"]
        .as_array()
        .cloned()
        .unwrap_or_default()
        .iter()
        .filter_map(|b| b["displayIcon"].as_str().map(String::from))
        .take(40)
        .collect();
    let spray_list: Vec<Spray> = sprays["data"]
        .as_array()
        .cloned()
        .unwrap_or_default()
        .iter()
        .filter_map(|s| {
            Some(Spray {
                name: s["displayName"].as_str()?.to_string(),
                icon: s["fullTransparentIcon"].as_str().or(s["displayIcon"].as_str()).map(String::from),
            })
        })
        .take(30)
        .collect();
    let title_list: Vec<String> = titles["data"]
        .as_array()
        .cloned()
        .unwrap_or_default()
        .iter()
        .filter_map(|t| t["titleText"].as_str().filter(|s| !s.is_empty()).map(String::from))
        .take(30)
        .collect();

    let mut hb = Heartbeat {
        state: "INGAME".into(),
        mode: Some("Dereceli".into()),
        puuid: "demo-self".into(),
        map_name: map.as_ref().map(|m| m.0.clone()),
        map_image: map.and_then(|m| m.1),
        server: "Frankfurt".into(),
        players: vec![],
    };

    let mut idx = 0usize;
    for (team, rows) in [("Blue", BLUE.iter()), ("Red", RED.iter())] {
        for r in rows {
            let agent = agents.values().find(|(n, _)| n == r.agent);
            let ws: Vec<Weapon> = weapons["data"]
                .as_array()
                .cloned()
                .unwrap_or_default()
                .iter()
                .map(|w| Weapon {
                    weapon: w["displayName"].as_str().unwrap_or("").to_string(),
                    skin_name: format!("Demo skin {}", idx + 1),
                    skin_icon: skin_icon(w, idx * 3 + 2)
                        .or_else(|| w["displayIcon"].as_str().map(String::from)),
                    buddy_icon: if idx % 2 == 0 { buddy_list.get(idx).cloned() } else { None },
                })
                .collect();
            hb.players.push(Player {
                puuid: if idx == 0 { "demo-self".into() } else { format!("demo-{idx}") },
                name: r.name.to_string(),
                party_number: r.party,
                predicted_party: r.predicted,
                agent: r.agent.to_string(),
                agent_img: agent.and_then(|a| a.1.clone()),
                rank: r.rank,
                peak_rank: r.peak,
                peak_rank_act: format!(" ({})", r.act),
                rr: r.rr,
                kd: r.kd,
                hs: r.hs,
                stats_ready: r.ready,
                win_pct: "52 (31)".into(),
                level: if r.level > 0 { Some(r.level) } else { None },
                team: team.into(),
                title: title_list.get(idx).cloned(),
                player_card: card_list.get(idx).cloned(),
                weapons: ws,
                sprays: spray_list.iter().skip(idx * 3).take(3).cloned().collect(),
                ..Default::default()
            });
            idx += 1;
        }
    }
    shared.set_status("");
    shared.set_hb(hb);
}
