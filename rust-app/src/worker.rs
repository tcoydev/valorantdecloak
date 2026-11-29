//! Arka plan ana döngüsü (main.py portu): durumu izler, paneli doldurur.

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde_json::Value;

use crate::consts::{gamemode_name, rank_info, server_city, PARTY_COLORS};
use crate::data::{Content, ValApi};
use crate::loadouts::{match_loadouts, self_loadout, LoadoutOut};
use crate::model::{Heartbeat, Player, Shared};
use crate::names::{is_placeholder, Names};
use crate::premades::Premades;
use crate::presence;
use crate::rank::{Rank, RankInfo};
use crate::riot::Riot;
use crate::rpc::Rpc;
use crate::stats::PlayerStats;
use crate::util::{gs, log, sleep};

struct Ctx {
    shared: Arc<Shared>,
    riot: Arc<Riot>,
    val: Arc<ValApi>,
    rank: Arc<Rank>,
    stats: Arc<PlayerStats>,
    names: Arc<Names>,
    premades: Arc<Premades>,
    rpc: Option<Arc<Rpc>>,
    season_id: String,
    agents: HashMap<String, (String, Option<String>)>,
    maps: HashMap<String, (String, Option<String>)>,
    inflight: Arc<Mutex<HashSet<String>>>,
}

fn level_of(v: &Value) -> Option<i64> {
    v.as_i64().or_else(|| v.as_str().and_then(|s| s.parse().ok()))
}

fn valid_level(l: Option<i64>) -> bool {
    l.map(|x| x > 0).unwrap_or(false)
}

pub fn run(shared: Arc<Shared>) {
    loop {
        let riot = Arc::new(Riot::connect(&shared));
        shared.set_status("Veriler yükleniyor...");
        let ctx = match setup(shared.clone(), riot) {
            Some(c) => c,
            None => {
                sleep(5.0);
                continue;
            }
        };
        shared.set_status("");
        session(&ctx);
        // Bağlantı koptu: panele bildir, yeniden bağlan.
        shared.set_hb(Heartbeat { state: "DISCONNECTED".into(), ..Default::default() });
        shared.set_status("VALORANT bağlantısı koptu, yeniden bağlanılıyor...");
        sleep(3.0);
    }
}

fn setup(shared: Arc<Shared>, riot: Arc<Riot>) -> Option<Ctx> {
    let cfg = shared.cfg();
    let val = Arc::new(ValApi::new());
    val.prewarm();
    let content = Arc::new(Content::fetch(&riot));
    let season_id = content.latest_season_id();
    log(format!("sezon id: {season_id}"));
    let agents = val.agents();
    let maps = val.maps();
    if let Ok(mut t) = shared.tier_icons.lock() {
        *t = val.tier_icons();
    }
    // RPC her zaman başlatılır; ayardan canlı açılıp kapatılır.
    let rpc = Some(Rpc::start(
        maps.iter().map(|(k, v)| (k.clone(), v.0.clone())).collect(),
        agents.iter().map(|(k, v)| (k.clone(), v.0.clone())).collect(),
        &shared.lang(),
        cfg.discord_rpc,
    ));
    *shared.rpc.lock().ok()? = rpc.clone();
    Some(Ctx {
        rank: Arc::new(Rank::new(riot.clone(), content)),
        stats: Arc::new(PlayerStats::new(riot.clone())),
        names: Arc::new(Names::new(riot.clone(), cfg.henrik_key.clone())),
        premades: Arc::new(Premades::new(riot.clone())),
        shared,
        riot,
        val,
        rpc,
        season_id,
        agents,
        maps,
        inflight: Arc::new(Mutex::new(HashSet::new())),
    })
}

fn session(ctx: &Ctx) {
    let mut last_state = String::new();
    let mut last_refresh = Instant::now();
    let mut failures = 0;
    let mut waited = 0;
    let mut last_proc_check = Instant::now();
    loop {
        apply_cfg(ctx);
        // Oyun kapandıysa oturumu bitir; run() tekrar oyunu beklemeye geçer.
        if last_proc_check.elapsed() >= Duration::from_secs(5) {
            last_proc_check = Instant::now();
            if !crate::util::valorant_running() {
                log("VALORANT kapandı");
                return;
            }
        }
        let Some(presences) = presence::get_presences(&ctx.riot) else {
            failures += 1;
            if failures >= 3 {
                return;
            }
            sleep(3.0);
            continue;
        };
        failures = 0;
        let puuid = ctx.riot.puuid();
        let Some(private) = presence::private_presence(&presences, &puuid) else {
            waited += 1;
            if waited % 5 == 0 {
                log(format!("oyun durumu bekleniyor... presence sayısı: {}", presences.len()));
            }
            ctx.shared.set_status("Oyun durumu bekleniyor...");
            sleep(2.0);
            continue;
        };
        ctx.shared.set_status("");
        if let Some(r) = &ctx.rpc {
            r.set_rpc(private.clone());
        }
        let Some(state) = presence::game_state(&private) else {
            sleep(2.0);
            continue;
        };
        let interval = match state.as_str() {
            "MENUS" => 5,
            "PREGAME" => 2,
            _ => 8,
        };
        let changed = state != last_state;
        if changed || last_refresh.elapsed() >= Duration::from_secs(interval) {
            if changed && state == "MENUS" {
                ctx.rank.invalidate();
            }
            if changed {
                log(format!("yeni oyun durumu: {state}"));
            }
            last_state = state.clone();
            last_refresh = Instant::now();
            build(ctx, &state, &private, &presences);
        }
        sleep(1.0);
    }
}

/// Ayarlar penceresindeki değişiklikleri çalışan bileşenlere uygular.
fn apply_cfg(ctx: &Ctx) {
    let cfg = ctx.shared.cfg();
    ctx.names.set_key(&cfg.henrik_key);
    if let Some(r) = &ctx.rpc {
        r.set_enabled(cfg.discord_rpc);
    }
}

fn gamemode_of(private: &Value) -> Option<String> {
    let party_state = presence::party_state(private);
    if private["provisioningFlow"].as_str() == Some("CustomGame") || party_state == "CUSTOM_GAME_SETUP" {
        Some("Custom Game".into())
    } else {
        gamemode_name(private["queueId"].as_str())
    }
}

fn spawn_once(ctx: &Ctx, key: String, f: impl FnOnce() + Send + 'static) {
    let inflight = ctx.inflight.clone();
    {
        let Ok(mut g) = inflight.lock() else { return };
        if !g.insert(key.clone()) {
            return;
        }
    }
    std::thread::spawn(move || {
        f();
        if let Ok(mut g) = inflight.lock() {
            g.remove(&key);
        }
    });
}

fn prefetch_ranks(ctx: &Ctx, players: &[Value]) {
    let mut subjects: Vec<String> = Vec::new();
    for p in players {
        let s = gs(p, "Subject");
        if !s.is_empty() && !subjects.contains(&s) && !ctx.rank.has(&s) {
            subjects.push(s);
        }
    }
    if subjects.len() < 2 {
        return;
    }
    let _ = ctx.riot.headers(false);
    for chunk in subjects.chunks(10) {
        std::thread::scope(|sc| {
            for s in chunk {
                sc.spawn(move || {
                    ctx.rank.request(s);
                });
            }
        });
    }
}

fn prefetch_async(ctx: &Ctx, players: &[Value], names: &HashMap<String, String>) {
    for p in players {
        let subject = gs(p, "Subject");
        if subject.is_empty() {
            continue;
        }
        if ctx.stats.peek(&subject).is_none() {
            let (stats, shared, s) = (ctx.stats.clone(), ctx.shared.clone(), subject.clone());
            spawn_once(ctx, format!("stats:{subject}"), move || {
                let r = stats.get(&s);
                shared.patch_player(&s, |pl| {
                    pl.kd = r.kd;
                    pl.hs = r.hs;
                    pl.stats_ready = true;
                });
            });
        }
        if !ctx.names.has_api_key() {
            continue;
        }
        let needs_name = is_placeholder(names.get(&subject).map(|s| s.as_str()));
        let riot_level = level_of(&p["PlayerIdentity"]["AccountLevel"]);
        let needs_level = !valid_level(riot_level) && ctx.names.cached_level(&subject).is_none();
        if needs_name || needs_level {
            let (names_c, shared, s) = (ctx.names.clone(), ctx.shared.clone(), subject.clone());
            spawn_once(ctx, format!("account:{subject}"), move || {
                let name = if needs_name {
                    let n = names_c.resolve_hidden(&s);
                    if is_placeholder(Some(&n)) { None } else { Some(n) }
                } else {
                    None
                };
                let level = if needs_level { names_c.resolve_level(&s) } else { None };
                if name.is_some() || level.is_some() {
                    shared.patch_player(&s, |pl| {
                        if let Some(n) = name {
                            pl.name = n;
                        }
                        if let Some(l) = level {
                            pl.level = Some(l);
                        }
                    });
                }
            });
        }
    }
}

fn effective_level(ctx: &Ctx, p: &Value) -> Option<i64> {
    let riot_level = level_of(&p["PlayerIdentity"]["AccountLevel"]);
    if valid_level(riot_level) {
        riot_level
    } else {
        ctx.names.cached_level(&gs(p, "Subject"))
    }
}

fn peak_act_string(ctx: &Ctx, r: &RankInfo) -> String {
    if !ctx.shared.cfg().peak_rank_act {
        return String::new();
    }
    let has_letter = r.peak_ep.chars().any(|c| c.is_alphabetic());
    if has_letter {
        format!(" ({}a{})", r.peak_ep, r.peak_act)
    } else {
        format!(" (e{}a{})", r.peak_ep, r.peak_act)
    }
}

#[allow(clippy::too_many_arguments)]
fn make_player(
    ctx: &Ctx,
    p: &Value,
    name: &str,
    rank: &RankInfo,
    party_number: u32,
    team: String,
    lo: Option<&LoadoutOut>,
) -> Player {
    let subject = gs(p, "Subject");
    let stats = ctx.stats.peek(&subject);
    let char_id = gs(p, "CharacterID").to_lowercase();
    let agent = ctx.agents.get(&char_id);
    let agent_name = agent.map(|a| a.0.clone()).unwrap_or_default();
    // Loadout yoksa (ajan seçimi, istek hatası) ikon valorant-api ajan listesinden gelir.
    let agent_img = lo.and_then(|l| l.agent_img.clone()).or_else(|| agent.and_then(|a| a.1.clone()));
    Player {
        puuid: subject.clone(),
        name: name.to_string(),
        party_number,
        agent: if agent_name.is_empty() && !char_id.is_empty() { "Unknown".into() } else { agent_name },
        agent_img,
        rank: rank.rank,
        peak_rank: rank.peak,
        peak_rank_act: peak_act_string(ctx, rank),
        rr: rank.rr,
        kd: stats.as_ref().and_then(|s| s.kd),
        hs: stats.as_ref().and_then(|s| s.hs),
        stats_ready: stats.is_some(),
        win_pct: format!("{} ({})", rank.win_rate, rank.games),
        level: effective_level(ctx, p),
        team,
        title: lo.and_then(|l| l.title.clone()),
        player_card: p["PlayerIdentity"]["PlayerCardID"].as_str().map(String::from),
        weapons: lo.map(|l| l.weapons.clone()).unwrap_or_default(),
        sprays: lo.map(|l| l.sprays.clone()).unwrap_or_default(),
        ..Default::default()
    }
}

fn update_rpc_rank(ctx: &Ctx, subject: &str, rank: &RankInfo) {
    if subject != ctx.riot.puuid() {
        return;
    }
    if let Some(r) = &ctx.rpc {
        r.set_rank(rank.rank, format!("{} | {}rr", rank_info(rank.rank).0, rank.rr));
    }
}

fn assign_party(
    puuid: &str,
    parties: &[(String, Vec<String>)],
    icons: &mut Vec<String>,
) -> u32 {
    for (id, members) in parties {
        if members.iter().any(|m| m == puuid) {
            if let Some(i) = icons.iter().position(|x| x == id) {
                return (i + 1) as u32;
            }
            if icons.len() < PARTY_COLORS.len() {
                icons.push(id.clone());
                return icons.len() as u32;
            }
        }
    }
    0
}

fn reconcile(ctx: &Ctx, hb: &mut Heartbeat) {
    for p in hb.players.iter_mut() {
        if let Some(s) = ctx.stats.peek(&p.puuid) {
            if !p.stats_ready {
                p.kd = s.kd;
                p.hs = s.hs;
                p.stats_ready = true;
            }
        }
        if let Some(n) = ctx.names.cached_name(&p.puuid) {
            if p.name != n {
                p.name = n;
            }
        }
        if !valid_level(p.level) {
            if let Some(l) = ctx.names.cached_level(&p.puuid) {
                p.level = Some(l);
            }
        }
    }
}

fn build(ctx: &Ctx, state: &str, private: &Value, presences: &[Value]) {
    let self_puuid = ctx.riot.puuid();
    let mut hb = Heartbeat {
        state: state.to_string(),
        mode: gamemode_of(private),
        puuid: self_puuid.clone(),
        ..Default::default()
    };
    let mut match_id = String::new();
    let mut players_json: Vec<Value> = Vec::new();

    match state {
        "INGAME" => {
            let Some((mid, stats)) = presence::coregame_stats(&ctx.riot) else { return };
            match_id = mid.clone();
            let mut players = stats["Players"].as_array().cloned().unwrap_or_default();
            for p in &players {
                if gs(p, "Subject") == self_puuid {
                    if let Some(r) = &ctx.rpc {
                        r.set_agent(&gs(p, "CharacterID"));
                    }
                }
            }
            let puuids: Vec<String> = players.iter().map(|p| gs(p, "Subject")).collect();
            presence::wait_for_presence(&ctx.riot, &puuids, 1.5);
            let names = ctx.names.get_names_fast(&puuids);
            prefetch_ranks(ctx, &players);
            prefetch_async(ctx, &players, &names);
            let loadouts = match_loadouts(&ctx.riot, &ctx.val, &mid, &players);

            let map_id = gs(&stats, "MapID").to_lowercase();
            if let Some((n, splash)) = ctx.maps.get(&map_id) {
                hb.map_name = Some(n.clone());
                hb.map_image = splash.clone();
            }
            hb.server = server_city(&gs(&stats, "GamePodID"));

            let parties = presence::party_json(&puuids, presences);
            // seviye azalan, sonra takım azalan (kararlı sıralama)
            players.sort_by(|a, b| {
                level_of(&b["PlayerIdentity"]["AccountLevel"])
                    .cmp(&level_of(&a["PlayerIdentity"]["AccountLevel"]))
            });
            players.sort_by(|a, b| gs(b, "TeamID").cmp(&gs(a, "TeamID")));
            let mut icons: Vec<String> = Vec::new();
            for p in &players {
                let subject = gs(p, "Subject");
                let rank = ctx.rank.get_rank(&subject, &ctx.season_id);
                update_rpc_rank(ctx, &subject, &rank);
                let party = assign_party(&subject, &parties, &mut icons);
                let name = names.get(&subject).cloned().unwrap_or_default();
                let pl = make_player(ctx, p, &name, &rank, party, gs(p, "TeamID"), loadouts.get(&subject));
                hb.players.push(pl);
            }
            players_json = players;
        }
        "PREGAME" => {
            let Some((mid, stats)) = presence::pregame_stats(&ctx.riot) else { return };
            match_id = mid;
            let mut players = stats["AllyTeam"]["Players"].as_array().cloned().unwrap_or_default();
            let puuids: Vec<String> = players.iter().map(|p| gs(p, "Subject")).collect();
            presence::wait_for_presence(&ctx.riot, &puuids, 1.5);
            let names = ctx.names.get_names_fast(&puuids);
            prefetch_ranks(ctx, &players);
            prefetch_async(ctx, &players, &names);
            let map_id = gs(&stats, "MapID").to_lowercase();
            if let Some((n, splash)) = ctx.maps.get(&map_id) {
                hb.map_name = Some(n.clone());
                hb.map_image = splash.clone();
            }
            hb.server = server_city(&gs(&stats, "GamePodID"));
            let presences2 = presence::get_presences(&ctx.riot).unwrap_or_else(|| presences.to_vec());
            let parties = presence::party_json(&puuids, &presences2);
            players.sort_by(|a, b| {
                level_of(&b["PlayerIdentity"]["AccountLevel"])
                    .cmp(&level_of(&a["PlayerIdentity"]["AccountLevel"]))
            });
            let team = stats["Teams"][0]["TeamID"].as_str().unwrap_or("").to_string();
            let mut icons: Vec<String> = Vec::new();
            for p in &players {
                let subject = gs(p, "Subject");
                let rank = ctx.rank.get_rank(&subject, &ctx.season_id);
                update_rpc_rank(ctx, &subject, &rank);
                let party = assign_party(&subject, &parties, &mut icons);
                let name = names.get(&subject).cloned().unwrap_or_default();
                hb.players.push(make_player(ctx, p, &name, &rank, party, team.clone(), None));
            }
        }
        "MENUS" => {
            let mut players = presence::party_members(&self_puuid, presences);
            let puuids: Vec<String> = players.iter().map(|p| gs(p, "Subject")).collect();
            let names = ctx.names.get_names_fast(&puuids);
            prefetch_ranks(ctx, &players);
            prefetch_async(ctx, &players, &names);
            let self_weapons = self_loadout(&ctx.riot, &ctx.val);
            players.sort_by(|a, b| {
                level_of(&b["PlayerIdentity"]["AccountLevel"])
                    .cmp(&level_of(&a["PlayerIdentity"]["AccountLevel"]))
            });
            for p in &players {
                let subject = gs(p, "Subject");
                let rank = ctx.rank.get_rank(&subject, &ctx.season_id);
                update_rpc_rank(ctx, &subject, &rank);
                let name = names.get(&subject).cloned().unwrap_or_default();
                let lo = if subject == self_puuid {
                    self_weapons.clone().map(|w| LoadoutOut { weapons: w, ..Default::default() })
                } else {
                    None
                };
                hb.players.push(make_player(ctx, p, &name, &rank, 0, String::new(), lo.as_ref()));
            }
        }
        _ => {
            sleep(2.0);
            return;
        }
    }

    reconcile(ctx, &mut hb);
    let puuids: Vec<String> = hb.players.iter().map(|p| p.puuid.clone()).collect();
    ctx.shared.set_hb(hb);

    if state == "INGAME" && !match_id.is_empty() {
        let shared = ctx.shared.clone();
        ctx.premades.update_for_match(&match_id, puuids, move |groups| {
            if let Ok(mut hb) = shared.hb.lock() {
                for p in hb.players.iter_mut() {
                    p.predicted_party = groups.get(&p.puuid).copied().unwrap_or(0);
                }
            }
            shared.repaint();
        });
    }
    let _ = players_json;
}
