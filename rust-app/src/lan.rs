//! Ağ paneli: aynı Wi-Fi'daki telefon/tablet tarayıcısından paneli açmak için
//! küçük bir HTTP sunucusu (webserver.py portu). Gömülü web/ dosyalarını ve
//! canlı maç verisini (/data) sunar. Ayarlardan açılıp kapatılır.

use std::net::UdpSocket;
use std::sync::{Arc, Mutex};

use serde_json::{json, Map, Value};

use crate::model::{Heartbeat, Shared};
use crate::util::log;

include!(concat!(env!("OUT_DIR"), "/web_files.rs"));

struct Running {
    server: Arc<tiny_http::Server>,
    port: u16,
}

static RUNNING: Mutex<Option<Running>> = Mutex::new(None);

/// Yerel ağ IP'si (paket gönderilmez; yalnızca çıkış arayüzü seçilir).
fn lan_ip() -> Option<String> {
    let s = UdpSocket::bind("0.0.0.0:0").ok()?;
    s.connect("8.8.8.8:80").ok()?;
    Some(s.local_addr().ok()?.ip().to_string())
}

/// Ayara göre sunucuyu başlatır/durdurur. Hata mesajı döndürebilir.
pub fn apply(shared: &Arc<Shared>, enabled: bool, port: u16) -> Result<(), String> {
    let Ok(mut running) = RUNNING.lock() else { return Err("kilit".into()) };
    if let Some(r) = running.as_ref() {
        if enabled && r.port == port {
            return Ok(());
        }
    }
    if let Some(r) = running.take() {
        r.server.unblock();
        log("ağ paneli durduruldu");
    }
    if let Ok(mut u) = shared.lan_url.lock() {
        *u = None;
    }
    if !enabled {
        return Ok(());
    }
    let server = tiny_http::Server::http(("0.0.0.0", port)).map_err(|e| {
        log(format!("ağ paneli başlatılamadı ({port}): {e}"));
        format!("{port} portu açılamadı: {e}")
    })?;
    let server = Arc::new(server);
    let ip = lan_ip();
    let url = format!("http://{}:{port}", ip.as_deref().unwrap_or("127.0.0.1"));
    log(format!("ağ paneli: {url}"));
    if let Ok(mut u) = shared.lan_url.lock() {
        *u = Some(url);
    }
    let (srv, sh) = (server.clone(), shared.clone());
    std::thread::spawn(move || serve(srv, sh, ip, port));
    *running = Some(Running { server, port });
    Ok(())
}

fn serve(server: Arc<tiny_http::Server>, shared: Arc<Shared>, ip: Option<String>, port: u16) {
    for req in server.incoming_requests() {
        let path = req.url().split('?').next().unwrap_or("/").to_string();
        let (body, ctype): (Vec<u8>, &str) = match path.as_str() {
            "/data" => {
                let hb = shared.hb.lock().map(|h| h.clone()).unwrap_or_default();
                (to_web_json(&hb).to_string().into_bytes(), "application/json; charset=utf-8")
            }
            "/info" => (json!({ "lan_ip": ip, "port": port }).to_string().into_bytes(), "application/json"),
            // Telefondaki panel masaüstü uygulamasını kapatamaz / dilini değiştirmez.
            "/lang" | "/quit" => (b"ok".to_vec(), "text/plain"),
            p => {
                let key = if p == "/" { "index.html" } else { p.trim_start_matches('/') };
                match WEB_FILES.iter().find(|(n, _)| *n == key) {
                    Some((n, bytes)) => (bytes.to_vec(), mime(n)),
                    None => {
                        let _ = req.respond(tiny_http::Response::empty(404));
                        continue;
                    }
                }
            }
        };
        let mut resp = tiny_http::Response::from_data(body);
        for (k, v) in [("Content-Type", ctype), ("Cache-Control", "no-store, must-revalidate")] {
            if let Ok(h) = tiny_http::Header::from_bytes(k.as_bytes(), v.as_bytes()) {
                resp.add_header(h);
            }
        }
        let _ = req.respond(resp);
    }
}

fn mime(name: &str) -> &'static str {
    match name.rsplit('.').next().unwrap_or("") {
        "html" => "text/html; charset=utf-8",
        "js" => "text/javascript; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "png" => "image/png",
        "svg" => "image/svg+xml",
        "woff2" => "font/woff2",
        "ico" => "image/x-icon",
        _ => "application/octet-stream",
    }
}

/// Heartbeat'i web panelinin beklediği (Python sürümüyle aynı) biçime çevirir.
fn to_web_json(hb: &Heartbeat) -> Value {
    let mut players = Map::new();
    for p in &hb.players {
        let mut weapons = Map::new();
        for (i, w) in p.weapons.iter().enumerate() {
            weapons.insert(
                i.to_string(),
                json!({
                    "weapon": w.weapon,
                    "skinDisplayName": w.skin_name,
                    "skinDisplayIcon": w.skin_icon,
                    "buddy_displayIcon": w.buddy_icon,
                }),
            );
        }
        let sprays: Map<String, Value> = p
            .sprays
            .iter()
            .enumerate()
            .map(|(i, s)| {
                (i.to_string(), json!({ "displayName": s.name, "displayIcon": s.icon, "fullTransparentIcon": s.icon }))
            })
            .collect();
        players.insert(
            p.puuid.clone(),
            json!({
                "puuid": p.puuid,
                "name": p.name,
                "partyNumber": p.party_number,
                "predictedParty": p.predicted_party,
                "agent": p.agent,
                "rank": p.rank,
                "peakRank": p.peak_rank,
                "peakRankAct": p.peak_rank_act,
                "peakRR": p.peak_rr,
                "rr": p.rr,
                "kd": p.kd.map(|k| (k * 100.0).round() / 100.0),
                "headshotPercentage": p.hs,
                "winPercentage": p.win_pct,
                "level": p.level,
                "agentImgLink": p.agent_img,
                "team": p.team,
                "sprays": if sprays.is_empty() { Value::Null } else { Value::Object(sprays) },
                "title": p.title,
                "playerCard": p.player_card,
                "weapons": if weapons.is_empty() { Value::Null } else { Value::Object(weapons) },
            }),
        );
    }
    json!({
        "time": crate::util::now_secs(),
        "state": if hb.state.is_empty() { Value::Null } else { json!(hb.state) },
        "mode": hb.mode,
        "puuid": hb.puuid,
        "map_name": hb.map_name,
        "map_image": hb.map_image,
        "server": hb.server,
        "players": players,
    })
}
