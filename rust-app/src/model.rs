use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use crate::config::Config;

#[derive(Clone, Debug, Default)]
pub struct Weapon {
    pub weapon: String,
    pub skin_name: String,
    pub skin_icon: Option<String>,
    pub buddy_icon: Option<String>,
}

#[derive(Clone, Debug, Default)]
pub struct Spray {
    pub name: String,
    pub icon: Option<String>,
}

#[derive(Clone, Debug, Default)]
pub struct Player {
    pub puuid: String,
    pub name: String,
    pub party_number: u32,
    pub predicted_party: u32,
    pub agent: String,
    pub agent_img: Option<String>,
    pub rank: i64,
    pub peak_rank: i64,
    pub peak_rank_act: String,
    pub peak_rr: Option<i64>,
    pub rr: i64,
    pub kd: Option<f64>,
    pub hs: Option<i64>,
    pub stats_ready: bool,
    pub win_pct: String,
    pub level: Option<i64>,
    pub team: String,
    pub title: Option<String>,
    pub player_card: Option<String>,
    pub weapons: Vec<Weapon>,
    pub sprays: Vec<Spray>,
}

#[derive(Clone, Debug, Default)]
pub struct Heartbeat {
    pub state: String,
    pub mode: Option<String>,
    pub puuid: String,
    pub map_name: Option<String>,
    pub map_image: Option<String>,
    pub server: String,
    /// Sıralı oyuncu listesi (ekranda görünme sırası).
    pub players: Vec<Player>,
}

impl Heartbeat {
    pub fn player_mut(&mut self, puuid: &str) -> Option<&mut Player> {
        self.players.iter_mut().find(|p| p.puuid == puuid)
    }
}

/// UI ile arka plan thread'i arasında paylaşılan durum.
pub struct Shared {
    pub hb: Mutex<Heartbeat>,
    /// Durum satırı ("VALORANT bekleniyor..." vb.)
    pub status: Mutex<String>,
    pub lang: Mutex<String>,
    pub ctx: Mutex<Option<eframe::egui::Context>>,
    pub tier_icons: Mutex<std::collections::HashMap<i64, String>>,
    pub rpc: Mutex<Option<Arc<crate::rpc::Rpc>>>,
    /// Canlı ayarlar (Ayarlar penceresi değiştirir, worker her turda okur).
    pub cfg: Mutex<Config>,
    /// Ağ paneli açıksa adresi (ör. http://192.168.1.20:1100).
    pub lan_url: Mutex<Option<String>>,
    /// VALORANT / Riot Client çalışmıyor, bağlantı bekleniyor.
    pub game_missing: AtomicBool,
}

impl Shared {
    pub fn new(cfg: &Config) -> Arc<Shared> {
        Arc::new(Shared {
            hb: Mutex::new(Heartbeat { state: "DISCONNECTED".into(), ..Default::default() }),
            status: Mutex::new(String::new()),
            lang: Mutex::new(cfg.lang.clone()),
            ctx: Mutex::new(None),
            tier_icons: Mutex::new(Default::default()),
            rpc: Mutex::new(None),
            cfg: Mutex::new(cfg.clone()),
            lan_url: Mutex::new(None),
            game_missing: AtomicBool::new(false),
        })
    }

    pub fn cfg(&self) -> Config {
        self.cfg.lock().map(|c| c.clone()).unwrap_or_else(|e| e.into_inner().clone())
    }

    pub fn game_missing(&self) -> bool {
        self.game_missing.load(Ordering::Relaxed)
    }

    pub fn set_game_missing(&self, v: bool) {
        if self.game_missing.swap(v, Ordering::Relaxed) != v {
            self.repaint();
        }
    }

    pub fn repaint(&self) {
        if let Ok(g) = self.ctx.lock() {
            if let Some(c) = g.as_ref() {
                c.request_repaint();
            }
        }
    }

    pub fn set_status(&self, s: &str) {
        if let Ok(mut g) = self.status.lock() {
            *g = s.to_string();
        }
        self.repaint();
    }

    pub fn set_hb(&self, hb: Heartbeat) {
        if let Ok(mut g) = self.hb.lock() {
            *g = hb;
        }
        self.repaint();
    }

    /// Arka plandan gelen veriyi (stat/isim/level) tek oyuncuya yazar.
    pub fn patch_player(&self, puuid: &str, f: impl FnOnce(&mut Player)) {
        if let Ok(mut g) = self.hb.lock() {
            if let Some(p) = g.player_mut(puuid) {
                f(p);
            }
        }
        self.repaint();
    }

    pub fn lang(&self) -> String {
        self.lang.lock().map(|l| l.clone()).unwrap_or_else(|_| "tr".into())
    }
}
