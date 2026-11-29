//! Riot yerel istemci + pd/glz istemcisi (requestsV.py portu).

use std::sync::Mutex;
use std::time::Duration;

use base64::Engine;
use reqwest::blocking::Client;
use reqwest::Method;
use serde_json::Value;

use crate::util::{local_appdata, log, sleep};

#[derive(Clone, Debug, Default)]
pub struct Lockfile {
    pub port: String,
    pub password: String,
}

#[derive(Clone, Debug)]
pub struct Headers {
    pub auth: String,
    pub jwt: String,
    pub platform: String,
    pub version: String,
}

pub struct Resp {
    pub status: u16,
    pub json: Value,
    pub text: String,
}

impl Resp {
    pub fn ok(&self) -> bool {
        (200..300).contains(&self.status)
    }
}

pub struct Riot {
    http: Client,
    lock: Mutex<Lockfile>,
    headers: Mutex<Option<Headers>>,
    pub puuid: Mutex<String>,
    pub region: String,
    pub pd_url: String,
    pub glz_url: String,
    client_version: String,
}

const PLATFORM: &str = "ew0KCSJwbGF0Zm9ybVR5cGUiOiAiUEMiLA0KCSJwbGF0Zm9ybU9TIjog\
IldpbmRvd3MiLA0KCSJwbGF0Zm9ybU9TVmVyc2lvbiI6ICIxMC4wLjE5\
MDQyLjEuMjU2LjY0Yml0IiwNCgkicGxhdGZvcm1DaGlwc2V0IjogIlVua25vd24iDQp9";

pub fn read_lockfile() -> Option<Lockfile> {
    let path = format!(r"{}\Riot Games\Riot Client\Config\lockfile", local_appdata());
    let text = std::fs::read_to_string(path).ok()?;
    let parts: Vec<&str> = text.trim().split(':').collect();
    if parts.len() < 4 {
        return None;
    }
    Some(Lockfile { port: parts[2].to_string(), password: parts[3].to_string() })
}

fn shooter_log() -> String {
    format!(r"{}\VALORANT\Saved\Logs\ShooterGame.log", local_appdata())
}

pub fn http_client(insecure: bool, timeout: u64) -> Client {
    Client::builder()
        .danger_accept_invalid_certs(insecure)
        .timeout(Duration::from_secs(timeout))
        .build()
        .unwrap_or_else(|_| Client::new())
}

impl Riot {
    /// Valorant açılana kadar bekler; bölge/sürüm bilgisini log dosyasından okur.
    pub fn connect(shared: &crate::model::Shared) -> Riot {
        let status = |s: &str| shared.set_status(s);
        status("VALORANT bekleniyor...");
        let lock = loop {
            if crate::util::valorant_running() {
                if let Some(l) = read_lockfile() {
                    break l;
                }
            }
            shared.set_game_missing(true);
            sleep(3.0);
        };
        shared.set_game_missing(false);
        log("lockfile açıldı");

        let (region, glz_a, glz_b, version) = loop {
            if let Ok(text) = std::fs::read_to_string(shooter_log()) {
                let mut pd = None;
                let mut glz = None;
                let mut ver = None;
                for line in text.lines() {
                    if pd.is_none() {
                        if let Some(i) = line.find(".a.pvp.net/account-xp/v1/") {
                            pd = line[..i].rsplit('.').next().map(|s| s.to_string());
                        }
                    }
                    if glz.is_none() {
                        if let Some(i) = line.find("https://glz-") {
                            let rest = &line[i + "https://glz-".len()..];
                            let mut it = rest.split('.');
                            if let (Some(a), Some(b)) = (it.next(), it.next()) {
                                glz = Some((a.to_string(), b.to_string()));
                            }
                        }
                    }
                    if ver.is_none() {
                        if let Some(i) = line.find("CI server version: ") {
                            ver = Some(line[i + "CI server version: ".len()..].trim().to_string());
                        }
                    }
                }
                if let (Some(pd), Some((a, b)), Some(v)) = (pd, glz, ver) {
                    let pd = if pd == "pbe" { "na".to_string() } else { pd };
                    break (pd, a, b, v);
                }
            }
            status("VALORANT günlükleri okunuyor...");
            sleep(2.0);
        };
        let pd_url = format!("https://pd.{}.a.pvp.net", region);
        let glz_url = format!("https://glz-{}.{}.a.pvp.net", glz_a, glz_b);
        log(format!("pd_url: {pd_url}, glz_url: {glz_url}, version: {version}"));

        let riot = Riot {
            http: http_client(true, 15),
            lock: Mutex::new(lock),
            headers: Mutex::new(None),
            puuid: Mutex::new(String::new()),
            region,
            pd_url,
            glz_url,
            client_version: version,
        };
        status("Oturum doğrulanıyor...");
        while riot.headers(true).is_none() {
            let running = crate::util::valorant_running();
            shared.set_game_missing(!running);
            status(if running { "Riot oturumu hazır değil, bekleniyor..." } else { "VALORANT bekleniyor..." });
            sleep(3.0);
            riot.reload_lockfile();
        }
        riot
    }

    fn local_auth(&self) -> (String, String) {
        let l = self.lock.lock().map(|l| l.clone()).unwrap_or_default();
        let basic = base64::engine::general_purpose::STANDARD.encode(format!("riot:{}", l.password));
        (format!("Basic {basic}"), l.port)
    }

    pub fn puuid(&self) -> String {
        self.puuid.lock().map(|p| p.clone()).unwrap_or_default()
    }

    pub fn reload_lockfile(&self) -> bool {
        match read_lockfile() {
            Some(l) => {
                if let Ok(mut g) = self.lock.lock() {
                    *g = l;
                }
                true
            }
            None => false,
        }
    }

    pub fn clear_headers(&self) {
        if let Ok(mut h) = self.headers.lock() {
            *h = None;
        }
    }

    /// Entitlement başlıkları; yoksa/yenileme isteniyorsa yerel istemciden alır.
    pub fn headers(&self, refresh: bool) -> Option<Headers> {
        if !refresh {
            if let Ok(h) = self.headers.lock() {
                if let Some(h) = h.as_ref() {
                    return Some(h.clone());
                }
            }
        }
        for attempt in 0..60 {
            let (auth, port) = self.local_auth();
            let url = format!("https://127.0.0.1:{port}/entitlements/v1/token");
            let resp = self.http.get(&url).header("Authorization", auth).send();
            let json: Value = match resp {
                Ok(r) => r.json().unwrap_or(Value::Null),
                Err(_) => {
                    sleep(1.0);
                    self.reload_lockfile();
                    continue;
                }
            };
            let msg = json["message"].as_str().unwrap_or("");
            if msg == "Entitlements token is not ready yet" {
                sleep(1.0);
                continue;
            }
            if msg == "Invalid URI format" {
                log(format!("Invalid uri format: {json}"));
                sleep(if attempt == 0 { 1.0 } else { 5.0 });
                continue;
            }
            let token = json["accessToken"].as_str()?.to_string();
            let jwt = json["token"].as_str().unwrap_or("").to_string();
            if let Some(sub) = json["subject"].as_str() {
                if let Ok(mut p) = self.puuid.lock() {
                    *p = sub.to_string();
                }
            }
            let h = Headers {
                auth: format!("Bearer {token}"),
                jwt,
                platform: PLATFORM.to_string(),
                version: self.client_version.clone(),
            };
            if let Ok(mut g) = self.headers.lock() {
                *g = Some(h.clone());
            }
            return Some(h);
        }
        None
    }

    fn apply(&self, rb: reqwest::blocking::RequestBuilder, h: &Headers) -> reqwest::blocking::RequestBuilder {
        rb.header("Authorization", &h.auth)
            .header("X-Riot-Entitlements-JWT", &h.jwt)
            .header("X-Riot-ClientPlatform", &h.platform)
            .header("X-Riot-ClientVersion", &h.version)
            .header("User-Agent", "ShooterGame/13 Windows/10.0.19043.1.256.64bit")
    }

    fn to_resp(r: reqwest::blocking::Response) -> Resp {
        let status = r.status().as_u16();
        let text = r.text().unwrap_or_default();
        let json = serde_json::from_str(&text).unwrap_or(Value::Null);
        Resp { status, json, text }
    }

    /// pd / glz / custom (tam URL) istekleri. Hata durumunda sınırlı yeniden deneme.
    pub fn fetch(&self, kind: &str, endpoint: &str, method: &str) -> Option<Resp> {
        let m = Method::from_bytes(method.to_uppercase().as_bytes()).unwrap_or(Method::GET);
        let url = match kind {
            "glz" => format!("{}{}", self.glz_url, endpoint),
            "pd" => format!("{}{}", self.pd_url, endpoint),
            _ => endpoint.to_string(),
        };
        let mut wait = 5.0;
        for _ in 0..5 {
            let h = self.headers(false)?;
            let resp = match self.apply(self.http.request(m.clone(), &url), &h).send() {
                Ok(r) => Self::to_resp(r),
                Err(e) => {
                    log(format!("{kind} bağlantı hatası: {endpoint} - {e}"));
                    return None;
                }
            };
            log(format!("fetch {kind} {endpoint} -> {}", resp.status));
            if resp.status == 404 {
                return Some(resp);
            }
            if resp.json["errorCode"].as_str() == Some("BAD_CLAIMS") {
                self.clear_headers();
                continue;
            }
            if resp.ok() {
                return Some(resp);
            }
            if kind == "custom" {
                self.clear_headers();
                return Some(resp);
            }
            log(format!("{kind} yanıt hatası {}: {}", resp.status, resp.text));
            sleep(wait + 5.0);
            wait += 5.0;
            self.clear_headers();
        }
        None
    }

    /// Yerel istemci (127.0.0.1) istekleri.
    pub fn local(&self, endpoint: &str) -> Option<Value> {
        for i in 0..3 {
            let (auth, port) = self.local_auth();
            let url = format!("https://127.0.0.1:{port}{endpoint}");
            match self
                .http
                .get(&url)
                .header("Authorization", auth)
                .timeout(Duration::from_secs(5))
                .send()
            {
                Ok(r) => {
                    let status = r.status().as_u16();
                    let json: Value = r.json().unwrap_or(Value::Null);
                    if status == 200 && json["errorCode"].as_str() != Some("RPC_ERROR") {
                        return Some(json);
                    }
                    log(format!("yerel API hazır değil ({status}), tekrar deneniyor"));
                }
                Err(_) => {
                    log(format!("yerel istek bağlantı hatası ({}/3)", i + 1));
                    self.reload_lockfile();
                }
            }
            sleep(2.0);
        }
        None
    }

    /// Tek denemelik, sonsuz döngüsüz pd GET (player_stats için).
    pub fn pd_get_once(&self, endpoint: &str) -> Result<Resp, String> {
        let h = self.headers(false).ok_or("başlık yok")?;
        let url = format!("{}{}", self.pd_url, endpoint);
        self.apply(self.http.get(&url), &h)
            .send()
            .map(Self::to_resp)
            .map_err(|e| e.to_string())
    }

    pub fn put_json(&self, url: &str, body: &Value) -> Option<Resp> {
        let h = self.headers(false)?;
        self.apply(self.http.put(url), &h)
            .json(body)
            .send()
            .map(Self::to_resp)
            .ok()
    }
}
