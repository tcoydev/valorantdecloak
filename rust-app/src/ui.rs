//! Yerel masaüstü paneli (egui). Orijinal web panelinin (panel-src) görünümünü taklit eder.

use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

use eframe::egui::{
    self, Align, Align2, Color32, CornerRadius, FontId, Layout, Margin, Mesh, Painter, Rect,
    RichText, Sense, Shape, Stroke, StrokeKind, UiBuilder, Vec2,
};

use crate::config::Config;
use crate::consts::{rank_info, HIDDEN_NAME, PARTY_COLORS};
use crate::model::{Heartbeat, Player, Shared, Weapon};
use crate::rpc::mode_i18n;

const BG: Color32 = Color32::from_rgb(14, 17, 25);
const CARD: Color32 = Color32::from_rgb(22, 26, 38);
const MUTED_BG: Color32 = Color32::from_rgb(35, 39, 56);
const BORDER: Color32 = Color32::from_rgba_premultiplied(30, 31, 34, 36);
const PRIMARY: Color32 = Color32::from_rgb(255, 70, 85);
const TEAM_A: Color32 = Color32::from_rgb(90, 160, 245);
const TEAM_B: Color32 = Color32::from_rgb(240, 85, 105);
const POSITIVE: Color32 = Color32::from_rgb(70, 215, 130);
const NEGATIVE: Color32 = Color32::from_rgb(240, 85, 105);
const GOLD: Color32 = Color32::from_rgb(240, 190, 70);
const FG: Color32 = Color32::from_rgb(242, 244, 248);
const MUTED: Color32 = Color32::from_rgb(174, 180, 198);
const LOGO: &[u8] = include_bytes!("../../assets/Logo.png");

pub struct App {
    shared: Arc<Shared>,
    skins_for: Option<String>,
    toast: Option<(String, Instant)>,
    settings: Option<SettingsDraft>,
}

/// Ayarlar penceresinde düzenlenen, henüz kaydedilmemiş değerler.
struct SettingsDraft {
    cfg: Config,
    port_text: String,
    show_key: bool,
    error: Option<String>,
}

struct T {
    waiting: &'static str,
    connecting: &'static str,
    no_players: &'static str,
    disconnected: &'static str,
    players: &'static str,
    players_title: &'static str,
    stats_note: &'static str,
    skins: &'static str,
    weapon_skins: &'static str,
    player_card: &'static str,
    buddy: &'static str,
    skins_empty: &'static str,
    copied: &'static str,
    team_a: &'static str,
    team_b: &'static str,
    team: &'static str,
    defense: &'static str,
    attack: &'static str,
    quit: &'static str,
    settings: &'static str,
    henrik_key: &'static str,
    henrik_hint: &'static str,
    show: &'static str,
    hide: &'static str,
    rpc: &'static str,
    rpc_hint: &'static str,
    peak_act: &'static str,
    peak_act_hint: &'static str,
    lan: &'static str,
    lan_hint: &'static str,
    port: &'static str,
    bad_port: &'static str,
    save: &'static str,
    cancel: &'static str,
    saved: &'static str,
    lan_open: &'static str,
    game_missing_title: &'static str,
    game_missing_body: &'static str,
    cats: [&'static str; 7],
    states: [&'static str; 4],
}

fn tr(lang: &str) -> T {
    if lang == "en" {
        T {
            waiting: "Waiting",
            connecting: "Connecting...",
            no_players: "No players yet.",
            disconnected: "Disconnected...",
            players: "players",
            players_title: "Players",
            stats_note: "K/D · HS: last 5 competitive matches",
            skins: "Skins",
            weapon_skins: "Weapon Skins",
            player_card: "PLAYER CARD",
            buddy: "Buddy",
            skins_empty: "Skin information is only available while in a match (in-game).",
            copied: "Copied: ",
            team_a: "Team A",
            team_b: "Team B",
            team: "Team",
            defense: "Defense",
            attack: "Attack",
            quit: "Close",
            settings: "Settings",
            henrik_key: "HenrikDev API key",
            henrik_hint: "Resolves hidden names and levels. Get one at api.henrikdev.xyz.",
            show: "Show",
            hide: "Hide",
            rpc: "Discord Rich Presence",
            rpc_hint: "Shows your match, agent and rank on your Discord profile.",
            peak_act: "Peak rank act",
            peak_act_hint: "Shows which act the peak rank was reached in, e.g. (e9a2).",
            lan: "Network panel",
            lan_hint: "Open the panel from a phone on the same Wi-Fi in its browser.",
            port: "Port",
            bad_port: "Port must be between 1024 and 65535.",
            save: "Save",
            cancel: "Cancel",
            saved: "Settings saved",
            lan_open: "Open on your phone: ",
            game_missing_title: "VALORANT is not running",
            game_missing_body: "Start the game; the panel connects automatically.",
            cats: ["SIDEARMS", "SMGS", "SHOTGUNS", "RIFLES", "MELEE", "SNIPER RIFLES", "MACHINE GUNS"],
            states: ["In Game", "Agent Select", "In Menu", "Disconnected"],
        }
    } else {
        T {
            waiting: "Bekleniyor",
            connecting: "Bağlanıyor...",
            no_players: "Henüz oyuncu yok.",
            disconnected: "Bağlantı kesildi...",
            players: "oyuncu",
            players_title: "Oyuncular",
            stats_note: "K/D · HS: son 5 dereceli maç",
            skins: "Skinler",
            weapon_skins: "Silah Skinleri",
            player_card: "OYUNCU KARTI",
            buddy: "Uğurluk",
            skins_empty: "Skin bilgisi yalnızca oyun sırasında (oyun içi) görüntülenebilir.",
            copied: "Kopyalandı: ",
            team_a: "Takım A",
            team_b: "Takım B",
            team: "Takım",
            defense: "Savunma",
            attack: "Atak",
            quit: "Kapat",
            settings: "Ayarlar",
            henrik_key: "HenrikDev API anahtarı",
            henrik_hint: "Gizli isimleri ve levelleri çözer. api.henrikdev.xyz adresinden alınır.",
            show: "Göster",
            hide: "Gizle",
            rpc: "Discord Rich Presence",
            rpc_hint: "Maçını, ajanını ve rankını Discord profilinde gösterir.",
            peak_act: "Peak rank act bilgisi",
            peak_act_hint: "En yüksek rankın hangi actte alındığını gösterir, ör. (e9a2).",
            lan: "Ağ paneli",
            lan_hint: "Aynı Wi-Fi'daki telefondan paneli tarayıcıda açmanı sağlar.",
            port: "Port",
            bad_port: "Port 1024 ile 65535 arasında olmalı.",
            save: "Kaydet",
            cancel: "Vazgeç",
            saved: "Ayarlar kaydedildi",
            lan_open: "Telefonda aç: ",
            game_missing_title: "VALORANT açık değil",
            game_missing_body: "Oyunu başlattığında panel otomatik olarak bağlanır.",
            cats: [
                "BEYLİK SİLAHLAR",
                "HAFİF MAKİNELİLER",
                "POMPALI TÜFEKLER",
                "TÜFEKLER",
                "YAKIN DÖVÜŞ SİLAHI",
                "KESKİN NİŞANCI TÜFEKLERİ",
                "MAKİNELİ TÜFEKLER",
            ],
            states: ["Oyunda", "Ajan Seçimi", "Menüde", "Bağlantı Kesildi"],
        }
    }
}

const RANKS_TR: [&str; 28] = [
    "Unranked", "Unranked", "Unranked", "Demir 1", "Demir 2", "Demir 3", "Bronz 1", "Bronz 2",
    "Bronz 3", "Gümüş 1", "Gümüş 2", "Gümüş 3", "Altın 1", "Altın 2", "Altın 3", "Platin 1",
    "Platin 2", "Platin 3", "Elmas 1", "Elmas 2", "Elmas 3", "Yücelik 1", "Yücelik 2",
    "Yücelik 3", "Immortal 1", "Immortal 2", "Immortal 3", "Radyant",
];

fn rank_label(tier: i64, lang: &str) -> String {
    if lang == "tr" {
        RANKS_TR.get(tier.max(0) as usize).copied().unwrap_or("?").to_string()
    } else {
        rank_info(tier).0.to_string()
    }
}

const WEAPON_GROUPS: [&[&str]; 7] = [
    &["Classic", "Shorty", "Frenzy", "Ghost", "Bandit", "Sheriff"],
    &["Stinger", "Spectre"],
    &["Bucky", "Judge"],
    &["Bulldog", "Guardian", "Warden", "Phantom", "Vandal"],
    &["Melee"],
    &["Marshal", "Outlaw", "Operator"],
    &["Ares", "Odin"],
];

fn rgb(c: (u8, u8, u8)) -> Color32 {
    Color32::from_rgb(c.0, c.1, c.2)
}

fn alpha(c: Color32, a: u8) -> Color32 {
    let [r, g, b, _] = c.to_array();
    Color32::from_rgba_unmultiplied(r, g, b, a)
}

fn split_name(n: &str) -> (&str, &str) {
    match n.rfind('#') {
        Some(i) => (&n[..i], &n[i..]),
        None => (if n.is_empty() { "?" } else { n }, ""),
    }
}

fn grad_h(p: &Painter, r: Rect, left: Color32, right: Color32) {
    let mut m = Mesh::default();
    m.colored_vertex(r.left_top(), left);
    m.colored_vertex(r.right_top(), right);
    m.colored_vertex(r.right_bottom(), right);
    m.colored_vertex(r.left_bottom(), left);
    m.add_triangle(0, 1, 2);
    m.add_triangle(0, 2, 3);
    p.add(Shape::mesh(m));
}

fn grad_v(p: &Painter, r: Rect, top: Color32, bottom: Color32) {
    let mut m = Mesh::default();
    m.colored_vertex(r.left_top(), top);
    m.colored_vertex(r.right_top(), top);
    m.colored_vertex(r.right_bottom(), bottom);
    m.colored_vertex(r.left_bottom(), bottom);
    m.add_triangle(0, 1, 2);
    m.add_triangle(0, 2, 3);
    p.add(Shape::mesh(m));
}

fn cell(ui: &mut egui::Ui, rect: Rect, layout: Layout, f: impl FnOnce(&mut egui::Ui)) {
    // new_child: üst düzenin imlecini hareket ettirmez (scope_builder ederdi).
    let mut child = ui.new_child(UiBuilder::new().max_rect(rect).layout(layout));
    f(&mut child);
}

fn load_system_font(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    let embedded: [(&str, &[u8]); 4] = [
        ("geist", include_bytes!("../assets/geist-latin-regular.ttf")),
        ("geist-ext", include_bytes!("../assets/geist-latin-ext-regular.ttf")),
        ("geist-b", include_bytes!("../assets/geist-latin-bold.ttf")),
        ("geist-ext-b", include_bytes!("../assets/geist-latin-ext-bold.ttf")),
    ];
    for (n, bytes) in embedded {
        fonts.font_data.insert(n.into(), Arc::new(egui::FontData::from_static(bytes)));
    }
    // Sembol/emoji yedeği için sistem fontu.
    let mut fallback = Vec::new();
    if let Ok(bytes) = std::fs::read(r"C:\Windows\Fonts\segoeui.ttf") {
        fonts.font_data.insert("system".into(), Arc::new(egui::FontData::from_owned(bytes)));
        fallback.push("system".to_string());
    }
    let mut regular = vec!["geist".to_string(), "geist-ext".to_string()];
    regular.extend(fallback.clone());
    let mut bold = vec!["geist-b".to_string(), "geist-ext-b".to_string()];
    bold.extend(fallback);
    if let Some(list) = fonts.families.get_mut(&egui::FontFamily::Proportional) {
        for n in regular.iter().rev() {
            list.insert(0, n.clone());
        }
    }
    fonts.families.insert(egui::FontFamily::Name("bold".into()), bold);
    ctx.set_fonts(fonts);
}

fn bold_family() -> egui::FontFamily {
    egui::FontFamily::Name("bold".into())
}

fn spaced(s: &str) -> String {
    s.chars().map(|c| c.to_string()).collect::<Vec<_>>().join("\u{200A}")
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>, shared: Arc<Shared>) -> App {
        egui_extras::install_image_loaders(&cc.egui_ctx);
        // En son eklenen yükleyici önce denenir: resimler diskten gelir.
        cc.egui_ctx.add_bytes_loader(Arc::new(crate::imgcache::DiskImageLoader::new()));
        load_system_font(&cc.egui_ctx);
        cc.egui_ctx.set_visuals(egui::Visuals::dark());
        cc.egui_ctx.all_styles_mut(|s| {
            s.visuals.panel_fill = BG;
            s.visuals.window_fill = CARD;
            s.visuals.window_stroke = Stroke::new(1.0, BORDER);
            s.visuals.override_text_color = Some(FG);
            s.spacing.item_spacing = Vec2::new(8.0, 6.0);
        });
        if let Ok(mut c) = shared.ctx.lock() {
            *c = Some(cc.egui_ctx.clone());
        }
        let skins_for = std::env::args().any(|a| a == "--skins").then(|| "demo-self".to_string());
        let settings = std::env::args().any(|a| a == "--settings").then(|| SettingsDraft::new(shared.cfg()));
        App { shared, skins_for, toast: None, settings }
    }

    fn show_toast(&mut self, msg: String) {
        self.toast = Some((msg, Instant::now()));
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Side {
    A,
    B,
    None,
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        let lang = self.shared.lang();
        let t = tr(&lang);
        let hb: Heartbeat = self.shared.hb.lock().map(|h| h.clone()).unwrap_or_default();
        let status = self.shared.status.lock().map(|s| s.clone()).unwrap_or_default();
        let tiers = self.shared.tier_icons.lock().map(|t| t.clone()).unwrap_or_default();

        let state_label = match hb.state.as_str() {
            "INGAME" => t.states[0],
            "PREGAME" => t.states[1],
            "MENUS" => t.states[2],
            "DISCONNECTED" => t.states[3],
            _ => t.waiting,
        };
        let live = matches!(hb.state.as_str(), "INGAME" | "PREGAME" | "MENUS");
        let mode_text = hb.mode.as_deref().map(|m| mode_i18n(m, &lang)).unwrap_or_default();
        let status_text = if !status.is_empty() {
            status.clone()
        } else if hb.state.is_empty() {
            t.connecting.to_string()
        } else if mode_text.is_empty() {
            state_label.to_string()
        } else {
            format!("{state_label} · {mode_text}")
        };

        egui::Panel::top("header")
            .frame(
                egui::Frame::new()
                    .fill(Color32::from_rgb(16, 19, 28))
                    .inner_margin(Margin::symmetric(24, 11))
                    .stroke(Stroke::new(1.0, BORDER)),
            )
            .show(ui, |ui| self.header(ui, &ctx, &lang, &t, &status_text, live));

        egui::CentralPanel::default().frame(egui::Frame::new().fill(BG)).show(ui, |ui| {
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                let avail = ui.available_width();
                let w = (avail - 32.0).clamp(300.0, 1280.0);
                let left = ((avail - w) / 2.0).max(0.0);
                ui.horizontal_top(|ui| {
                    ui.add_space(left);
                    ui.vertical(|ui| {
                        ui.set_width(w);
                        ui.add_space(20.0);
                        self.hero(ui, w, &hb, state_label, &mode_text);
                        ui.add_space(20.0);
                        self.body(ui, &ctx, w, &hb, &tiers, &t, &lang);
                        ui.add_space(24.0);
                        ui.vertical_centered(|ui| {
                            ui.label(RichText::new("Valorant Decloak by tcoy").size(12.0).color(MUTED));
                        });
                        ui.add_space(16.0);
                    });
                });
            });
        });

        if let Some(puuid) = self.skins_for.clone() {
            if let Some(p) = hb.players.iter().find(|p| p.puuid == puuid) {
                let screen = ctx.content_rect();
                let size = Vec2::new(
                    (screen.width() - 60.0).clamp(560.0, 1040.0),
                    (screen.height() - 60.0).clamp(420.0, 700.0),
                );
                let mut close = false;
                egui::Window::new("skins_window")
                    .title_bar(false)
                    .collapsible(false)
                    .resizable(false)
                    .fixed_size(size)
                    .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
                    .frame(
                        egui::Frame::new()
                            .fill(CARD)
                            .stroke(Stroke::new(1.0, BORDER))
                            .corner_radius(14)
                            .inner_margin(Margin::same(0)),
                    )
                    .show(&ctx, |ui| {
                        close = skins_view(ui, p, &t, size);
                    });
                if close || ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
                    self.skins_for = None;
                }
            } else if !hb.players.is_empty() {
                self.skins_for = None;
            }
        }

        if self.settings.is_some() {
            self.settings_window(&ctx, &t);
        }

        if let Some((msg, at)) = self.toast.clone() {
            if at.elapsed() < Duration::from_millis(1400) {
                egui::Area::new(egui::Id::new("toast"))
                    .anchor(Align2::CENTER_BOTTOM, Vec2::new(0.0, -24.0))
                    .show(&ctx, |ui| {
                        egui::Frame::new()
                            .fill(Color32::from_rgb(30, 34, 48))
                            .stroke(Stroke::new(1.0, BORDER))
                            .corner_radius(8)
                            .inner_margin(Margin::symmetric(14, 8))
                            .show(ui, |ui| ui.label(msg));
                    });
                ctx.request_repaint_after(Duration::from_millis(200));
            } else {
                self.toast = None;
            }
        }
        if live {
            ctx.request_repaint_after(Duration::from_millis(60));
        }
    }
}

impl App {
    fn header(
        &mut self,
        ui: &mut egui::Ui,
        ctx: &egui::Context,
        lang: &str,
        t: &T,
        status_text: &str,
        live: bool,
    ) {
        ui.horizontal(|ui| {
            ui.add(egui::Image::from_bytes("bytes://logo.png", LOGO).fit_to_exact_size(Vec2::splat(32.0)));
            ui.add_space(4.0);
            ui.spacing_mut().item_spacing.x = 5.0;
            ui.label(RichText::new(spaced("VALORANT")).size(14.0).family(bold_family()).color(FG));
            ui.label(RichText::new(spaced("DECLOAK")).size(14.0).family(bold_family()).color(PRIMARY));

            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let (r, resp) = ui.allocate_exact_size(Vec2::splat(34.0), Sense::click());
                let hov = resp.hovered();
                ui.painter().rect(
                    r,
                    8,
                    if hov { PRIMARY } else { Color32::TRANSPARENT },
                    Stroke::new(1.0, if hov { PRIMARY } else { BORDER }),
                    StrokeKind::Inside,
                );
                ui.painter().text(r.center(), Align2::CENTER_CENTER, "✕", FontId::proportional(13.0), FG);
                if resp.on_hover_text(t.quit).clicked() {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
                ui.add_space(4.0);
                if icon_button(ui, "⚙", self.settings.is_some()).on_hover_text(t.settings).clicked() {
                    self.settings = match self.settings {
                        Some(_) => None,
                        None => Some(SettingsDraft::new(self.shared.cfg())),
                    };
                }
                ui.add_space(4.0);
                for code in ["EN", "TR"] {
                    let sel = lang.eq_ignore_ascii_case(code);
                    let b = egui::Button::new(
                        RichText::new(code).size(12.5).family(bold_family()).color(if sel { FG } else { MUTED }),
                    )
                    .fill(if sel { MUTED_BG } else { Color32::TRANSPARENT })
                    .stroke(Stroke::new(1.0, BORDER))
                    .corner_radius(7)
                    .min_size(Vec2::new(34.0, 28.0));
                    if ui.add(b).clicked() && !sel {
                        let new = code.to_lowercase();
                        if let Ok(mut l) = self.shared.lang.lock() {
                            *l = new.clone();
                        }
                        if let Some(r) = self.shared.rpc.lock().ok().and_then(|r| r.clone()) {
                            r.set_lang(&new);
                        }
                        let cfg = {
                            let mut c = match self.shared.cfg.lock() {
                                Ok(c) => c,
                                Err(e) => e.into_inner(),
                            };
                            c.lang = new.clone();
                            c.clone()
                        };
                        cfg.save();
                    }
                }
                ui.add_space(6.0);
                egui::Frame::new()
                    .stroke(Stroke::new(1.0, BORDER))
                    .corner_radius(14)
                    .inner_margin(Margin::symmetric(12, 5))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            let (r, _) = ui.allocate_exact_size(Vec2::splat(12.0), Sense::hover());
                            let c = if live { POSITIVE } else { Color32::from_gray(110) };
                            if live {
                                let k = (ui.input(|i| i.time) * 3.0).sin() as f32 * 0.5 + 0.5;
                                ui.painter().circle_filled(
                                    r.center(),
                                    4.0 + 2.0 * k,
                                    alpha(c, (80.0 * (1.0 - k)) as u8 + 15),
                                );
                            }
                            ui.painter().circle_filled(r.center(), 3.5, c);
                            ui.label(RichText::new(status_text).size(12.5).color(MUTED));
                        });
                    });
            });
        });
    }

    fn hero(&mut self, ui: &mut egui::Ui, w: f32, hb: &Heartbeat, state_label: &str, mode_text: &str) {
        let h = 208.0;
        let (rect, _) = ui.allocate_exact_size(Vec2::new(w, h), Sense::hover());
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, 12, CARD);
        if let Some(url) = &hb.map_image {
            let img_h = w * 9.0 / 16.0;
            let img_rect = Rect::from_center_size(rect.center(), Vec2::new(w, img_h));
            let mut child = ui.new_child(UiBuilder::new().max_rect(rect));
            child.set_clip_rect(rect);
            hq(url.as_str()).paint_at(&child, img_rect);
        }
        let clear = alpha(BG, 0);
        grad_h(&painter, rect, alpha(BG, 235), alpha(BG, 30));
        grad_v(&painter, rect, clear, alpha(BG, 230));
        painter.rect_stroke(rect, 12, Stroke::new(1.0, BORDER), StrokeKind::Inside);

        let label = state_label.to_uppercase();
        let galley = painter.layout_no_wrap(label, FontId::proportional(12.5), PRIMARY);
        let pad = Vec2::new(10.0, 4.0);
        let badge = Rect::from_min_size(
            egui::pos2(rect.min.x + 28.0, rect.max.y - 136.0),
            galley.size() + pad * 2.0,
        );
        painter.rect(badge, 12, alpha(PRIMARY, 38), Stroke::new(1.0, alpha(PRIMARY, 100)), StrokeKind::Inside);
        painter.galley(badge.min + pad, galley, PRIMARY);

        let map_name = hb.map_name.clone().unwrap_or_else(|| "Valorant Decloak".into());
        painter.text(
            egui::pos2(rect.min.x + 28.0, rect.max.y - 82.0),
            Align2::LEFT_CENTER,
            map_name,
            FontId::new(48.0, bold_family()),
            FG,
        );
        let mut line = mode_text.to_string();
        if !hb.server.is_empty() {
            if !line.is_empty() {
                line.push_str(" • ");
            }
            line.push_str(&hb.server);
        }
        painter.text(
            egui::pos2(rect.min.x + 28.0, rect.max.y - 38.0),
            Align2::LEFT_CENTER,
            line,
            FontId::proportional(14.0),
            MUTED,
        );
    }

    #[allow(clippy::too_many_arguments)]
    fn body(
        &mut self,
        ui: &mut egui::Ui,
        ctx: &egui::Context,
        w: f32,
        hb: &Heartbeat,
        tiers: &HashMap<i64, String>,
        t: &T,
        _lang: &str,
    ) {
        if hb.players.is_empty() {
            ui.add_space(30.0);
            ui.vertical_centered(|ui| {
                if self.shared.game_missing() {
                    ui.label(
                        RichText::new(t.game_missing_title).size(20.0).family(bold_family()).color(FG),
                    );
                    ui.add_space(6.0);
                    ui.label(RichText::new(t.game_missing_body).size(14.0).color(MUTED));
                    ui.add_space(14.0);
                    ui.spinner();
                    return;
                }
                let msg = if hb.state == "DISCONNECTED" { t.disconnected } else { t.no_players };
                ui.label(RichText::new(msg).size(15.0).color(MUTED));
                ui.add_space(8.0);
                ui.spinner();
            });
            return;
        }
        let mut teams: Vec<String> = Vec::new();
        for p in &hb.players {
            if !p.team.is_empty() && !teams.contains(&p.team) {
                teams.push(p.team.clone());
            }
        }
        teams.sort_by_key(|s| match s.as_str() {
            "Blue" => 0,
            "Red" => 1,
            _ => 2,
        });
        let label = |team: &str, idx: usize| -> (String, Side) {
            let (mut l, side) = match team {
                "Blue" => (t.team_a.to_string(), Side::A),
                "Red" => (t.team_b.to_string(), Side::B),
                _ => (format!("{} {}", t.team, (b'A' + idx as u8) as char), Side::None),
            };
            if hb.state == "PREGAME" && (team == "Blue" || team == "Red") {
                l.push_str(" - ");
                l.push_str(if team == "Blue" { t.defense } else { t.attack });
            }
            (l, side)
        };

        if teams.len() == 2 && w >= 860.0 {
            let gap = 20.0;
            let cw = (w - gap) / 2.0;
            let mut groups: Vec<(String, Side, Vec<Player>)> = Vec::new();
            for (i, tm) in teams.iter().enumerate() {
                let (title, side) = label(tm, i);
                groups.push((title, side, hb.players.iter().filter(|p| &p.team == tm).cloned().collect()));
            }
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                for (title, side, list) in groups.iter() {
                    ui.vertical(|ui| {
                        ui.set_width(cw);
                        self.team_card(ui, ctx, cw, title, *side, list, hb, tiers, t);
                    });
                }
            });
        } else if teams.len() >= 2 {
            for (i, tm) in teams.iter().enumerate() {
                let (title, side) = label(tm, i);
                let list: Vec<Player> = hb.players.iter().filter(|p| &p.team == tm).cloned().collect();
                self.team_card(ui, ctx, w, &title, side, &list, hb, tiers, t);
                ui.add_space(16.0);
            }
        } else {
            let (title, side) = match teams.first() {
                Some(tm) => label(tm, 0),
                None => (t.players_title.to_string(), Side::None),
            };
            let cw = w.min(780.0);
            let left = (w - cw) / 2.0;
            ui.horizontal_top(|ui| {
                ui.add_space(left);
                ui.vertical(|ui| {
                    ui.set_width(cw);
                    self.team_card(ui, ctx, cw, &title, side, &hb.players, hb, tiers, t);
                });
            });
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn team_card(
        &mut self,
        ui: &mut egui::Ui,
        ctx: &egui::Context,
        w: f32,
        title: &str,
        side: Side,
        list: &[Player],
        hb: &Heartbeat,
        tiers: &HashMap<i64, String>,
        t: &T,
    ) {
        let side_col = match side {
            Side::A => TEAM_A,
            Side::B => TEAM_B,
            Side::None => FG,
        };
        let lang = self.shared.lang();
        egui::Frame::new()
            .fill(CARD)
            .stroke(Stroke::new(1.0, BORDER))
            .corner_radius(12)
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing = Vec2::ZERO;
                let iw = w - 2.0;
                ui.set_width(iw);
                let (hr, _) = ui.allocate_exact_size(Vec2::new(iw, 56.0), Sense::hover());
                let p = ui.painter();
                p.rect_filled(hr, CornerRadius { nw: 11, ne: 11, sw: 0, se: 0 }, alpha(MUTED_BG, 90));
                if side != Side::None {
                    p.rect_filled(
                        Rect::from_min_size(hr.min, Vec2::new(3.0, hr.height())),
                        CornerRadius { nw: 11, ne: 0, sw: 0, se: 0 },
                        side_col,
                    );
                }
                p.text(
                    egui::pos2(hr.min.x + 18.0, hr.center().y),
                    Align2::LEFT_CENTER,
                    title.to_uppercase(),
                    FontId::new(14.0, bold_family()),
                    side_col,
                );
                p.text(
                    egui::pos2(hr.max.x - 16.0, hr.center().y),
                    Align2::RIGHT_CENTER,
                    format!("{} {}", list.len(), t.players.to_uppercase()),
                    FontId::proportional(12.5),
                    MUTED,
                );
                p.hline(hr.x_range(), hr.max.y, Stroke::new(1.0, BORDER));

                let act_w = 92.0;
                let peak_w = 72.0;
                let lvl_w = if iw >= 540.0 { 54.0 } else { 0.0 };
                let hs_w = if iw >= 460.0 { 54.0 } else { 0.0 };
                let kd_w = 56.0;
                let player_w = (iw - (act_w + peak_w + lvl_w + hs_w + kd_w)).max(120.0);
                let widths = [player_w, kd_w, hs_w, lvl_w, peak_w, act_w];

                let (cr, _) = ui.allocate_exact_size(Vec2::new(iw, 40.0), Sense::hover());
                let cols = Cols::new(cr, widths);
                let hp = ui.painter();
                let f = FontId::new(12.5, bold_family());
                hp.text(egui::pos2(cr.min.x + 16.0, cr.center().y), Align2::LEFT_CENTER, t.players_title, f.clone(), MUTED);
                hp.text(cols.kd.center(), Align2::CENTER_CENTER, "K/D", f.clone(), MUTED);
                if hs_w > 0.0 {
                    hp.text(cols.hs.center(), Align2::CENTER_CENTER, "HS", f.clone(), MUTED);
                }
                if lvl_w > 0.0 {
                    hp.text(cols.lvl.center(), Align2::CENTER_CENTER, "LVL", f.clone(), MUTED);
                }
                hp.text(cols.peak.center(), Align2::CENTER_CENTER, "PEAK", f, MUTED);
                hp.hline(cr.x_range(), cr.max.y, Stroke::new(1.0, BORDER));

                for pl in list {
                    self.player_row(ui, ctx, iw, widths, pl, hb, tiers, t, &lang);
                }
                let (nr, _) = ui.allocate_exact_size(Vec2::new(iw, 34.0), Sense::hover());
                ui.painter().hline(nr.x_range(), nr.min.y, Stroke::new(1.0, BORDER));
                ui.painter().text(
                    egui::pos2(nr.min.x + 16.0, nr.center().y),
                    Align2::LEFT_CENTER,
                    t.stats_note,
                    FontId::proportional(12.0),
                    MUTED,
                );
            });
    }

    #[allow(clippy::too_many_arguments)]
    fn player_row(
        &mut self,
        ui: &mut egui::Ui,
        ctx: &egui::Context,
        iw: f32,
        widths: [f32; 6],
        p: &Player,
        hb: &Heartbeat,
        tiers: &HashMap<i64, String>,
        t: &T,
        lang: &str,
    ) {
        let hs_w = widths[2];
        let lvl_w = widths[3];
        let is_self = p.puuid == hb.puuid;
        let real = (p.party_number > 0)
            .then(|| rgb(PARTY_COLORS[(p.party_number as usize - 1) % PARTY_COLORS.len()]));
        let predicted = if real.is_none() && p.predicted_party > 0 {
            Some(rgb(PARTY_COLORS[(p.predicted_party as usize - 1) % PARTY_COLORS.len()]))
        } else {
            None
        };

        let (row, resp) = ui.allocate_exact_size(Vec2::new(iw, 70.0), Sense::hover());
        let painter = ui.painter();
        let _ = &resp;
        let bar = Rect::from_min_size(row.min, Vec2::new(3.0, row.height()));
        if is_self {
            grad_h(painter, row, alpha(GOLD, 32), alpha(GOLD, 0));
            painter.rect_filled(bar, 0, GOLD);
        } else if let Some(c) = real {
            grad_h(painter, row, alpha(c, 40), alpha(c, 0));
            painter.rect_filled(bar, 0, c);
        } else if let Some(c) = predicted {
            grad_h(painter, row, alpha(c, 20), alpha(c, 0));
            let mut y = row.min.y + 2.0;
            while y < row.max.y - 2.0 {
                let y2 = (y + 4.0).min(row.max.y - 2.0);
                painter.rect_filled(
                    Rect::from_min_max(egui::pos2(row.min.x, y), egui::pos2(row.min.x + 3.0, y2)),
                    0,
                    c,
                );
                y += 9.0;
            }
        }
        painter.hline(row.x_range(), row.max.y, Stroke::new(1.0, alpha(Color32::WHITE, 10)));

        let cols = Cols::new(row, widths);

        let pr = Rect::from_min_max(
            egui::pos2(cols.player.min.x + 14.0, cols.player.min.y),
            egui::pos2(cols.player.max.x - 4.0, cols.player.max.y),
        );
        cell(ui, pr, Layout::left_to_right(Align::Center), |ui| {
            ui.spacing_mut().item_spacing = Vec2::new(10.0, 2.0);
            let img = p.agent_img.clone().or_else(|| {
                p.player_card
                    .as_ref()
                    .map(|c| format!("https://media.valorant-api.com/playercards/{c}/smallart.png"))
            });
            let (ar, aresp) = ui.allocate_exact_size(Vec2::splat(40.0), Sense::hover());
            ui.painter().rect_filled(ar, 8, Color32::BLACK);
            match img {
                Some(url) => {
                    hq(url.as_str())
                        .fit_to_exact_size(Vec2::splat(40.0))
                        .corner_radius(8)
                        .paint_at(ui, ar);
                }
                None => {
                    ui.painter().text(ar.center(), Align2::CENTER_CENTER, "▲", FontId::proportional(18.0), PRIMARY);
                }
            }
            aresp.on_hover_text(format!("{} • WR {}", p.agent, p.win_pct));

            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(4.0, 3.0);
                ui.set_max_width((pr.width() - 52.0).max(60.0));
                ui.add_space(11.0);
                let (name, tag) = split_name(&p.name);
                ui.horizontal(|ui| {
                    let lbl = egui::Label::new(
                        RichText::new(name).size(15.0).family(bold_family()).color(if is_self { GOLD } else { FG }),
                    )
                    .truncate()
                    .sense(Sense::click());
                    let r = ui
                        .add(lbl)
                        .on_hover_text(if p.name == HIDDEN_NAME { "PUUID" } else { &p.name })
                        .on_hover_cursor(egui::CursorIcon::PointingHand);
                    if !tag.is_empty() {
                        ui.label(RichText::new(tag).size(12.5).color(MUTED));
                    }
                    if r.clicked() {
                        let text = if p.name == HIDDEN_NAME { p.puuid.clone() } else { p.name.clone() };
                        ctx.copy_text(text.clone());
                        self.show_toast(format!("{}{}", t.copied, text));
                    }
                });
                ui.horizontal(|ui| {
                    let (_, rcol) = rank_info(p.rank);
                    egui::Frame::new()
                        .fill(alpha(MUTED_BG, 110))
                        .stroke(Stroke::new(1.0, BORDER))
                        .corner_radius(6)
                        .inner_margin(Margin { left: 4, right: 7, top: 1, bottom: 1 })
                        .show(ui, |ui| {
                            ui.spacing_mut().item_spacing = Vec2::new(5.0, 0.0);
                            ui.set_min_width(88.0);
                            ui.horizontal(|ui| {
                                if let Some(i) = tiers.get(&p.rank) {
                                    ui.add(hq(i.as_str()).fit_to_exact_size(Vec2::splat(16.0)));
                                }
                                ui.label(
                                    RichText::new(rank_label(p.rank, lang)).size(12.5).family(bold_family()).color(rgb(rcol)),
                                );
                            });
                        });
                    if p.rank > 2 || p.rr > 0 {
                        ui.label(RichText::new(format!("{} RR", p.rr)).size(12.5).color(MUTED));
                    }
                });
            });
        });

        let center = Layout::centered_and_justified(egui::Direction::TopDown);
        let dash = |ui: &mut egui::Ui| {
            ui.label(RichText::new("–").color(alpha(MUTED, 110)));
        };
        cell(ui, cols.kd, center, |ui| match p.kd {
            Some(kd) => {
                ui.label(
                    RichText::new(format!("{kd}"))
                        .size(15.0)
                        .family(bold_family())
                        .color(if kd >= 1.0 { POSITIVE } else { NEGATIVE }),
                );
            }
            None => dash(ui),
        });
        if hs_w > 0.0 {
            cell(ui, cols.hs, center, |ui| match p.hs {
                Some(h) => {
                    ui.label(RichText::new(format!("{h}%")).size(15.0).family(bold_family()));
                }
                None => dash(ui),
            });
        }
        if lvl_w > 0.0 {
            cell(ui, cols.lvl, center, |ui| match (p.stats_ready, p.level) {
                (true, Some(l)) if l > 0 => {
                    ui.label(RichText::new(l.to_string()).size(15.0).family(bold_family()).color(MUTED));
                }
                _ => dash(ui),
            });
        }
        if p.stats_ready && p.peak_rank > 2 {
            cell(ui, cols.peak, Layout::top_down(Align::Center), |ui| {
                ui.spacing_mut().item_spacing = Vec2::new(0.0, 2.0);
                ui.add_space(12.0);
                if let Some(i) = tiers.get(&p.peak_rank) {
                    ui.add(hq(i.as_str()).fit_to_exact_size(Vec2::splat(22.0)))
                        .on_hover_text(format!("Peak: {}", rank_label(p.peak_rank, lang)));
                } else {
                    ui.label(RichText::new(rank_label(p.peak_rank, lang)).size(11.0));
                }
                let sub = match p.peak_rr {
                    Some(r) => format!("{r} RR"),
                    None => p.peak_rank_act.replace(['(', ')', ' '], ""),
                };
                ui.label(RichText::new(sub).size(11.5).family(bold_family()).color(GOLD));
            });
        }

        let ar = Rect::from_min_max(
            egui::pos2(cols.act.min.x + 4.0, cols.act.min.y + 14.0),
            egui::pos2(cols.act.max.x - 12.0, cols.act.max.y - 12.0),
        );
        cell(ui, ar, Layout::top_down(Align::Min), |ui| {
            ui.spacing_mut().item_spacing = Vec2::new(4.0, 4.0);
            let btn = |ui: &mut egui::Ui, text: &str, w: f32| {
                ui.add(
                    egui::Button::new(RichText::new(text).size(10.5).family(bold_family()).color(MUTED))
                        .fill(Color32::TRANSPARENT)
                        .stroke(Stroke::new(1.0, BORDER))
                        .corner_radius(6)
                        .min_size(Vec2::new(w, 20.0)),
                )
            };
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(4.0, 0.0);
                let bw = (ar.width() - 4.0) / 2.0;
                if btn(ui, "TRK", bw).clicked() {
                    ctx.open_url(egui::OpenUrl::new_tab(format!(
                        "https://tracker.gg/valorant/profile/riot/{}/overview",
                        p.name.replace('#', "%23")
                    )));
                }
                if btn(ui, "VTL", bw).clicked() {
                    ctx.open_url(egui::OpenUrl::new_tab(format!("https://vtl.lol/id/{}", p.puuid)));
                }
            });
            if btn(ui, t.skins, ar.width()).clicked() {
                self.skins_for = Some(p.puuid.clone());
            }
        });
    }
}

struct Cols {
    player: Rect,
    kd: Rect,
    hs: Rect,
    lvl: Rect,
    peak: Rect,
    act: Rect,
}

impl Cols {
    /// widths: [player, kd, hs, lvl, peak, act]
    fn new(row: Rect, widths: [f32; 6]) -> Cols {
        let mut x = row.min.x;
        let mut rects = Vec::with_capacity(6);
        for w in widths {
            rects.push(Rect::from_min_max(egui::pos2(x, row.min.y), egui::pos2(x + w, row.max.y)));
            x += w;
        }
        Cols {
            player: rects[0],
            kd: rects[1],
            hs: rects[2],
            lvl: rects[3],
            peak: rects[4],
            act: rects[5],
        }
    }
}

const CARD_W: f32 = 168.0;
const CARD_H: f32 = 96.0;

fn weapon_card(ui: &mut egui::Ui, label: &str, w: Option<&Weapon>, buddy_tip: &str) {
    let (r, resp) = ui.allocate_exact_size(Vec2::new(CARD_W, CARD_H), Sense::hover());
    let hov = resp.hovered();
    ui.painter().rect(
        r,
        8,
        alpha(MUTED_BG, if hov { 120 } else { 70 }),
        Stroke::new(1.0, BORDER),
        StrokeKind::Inside,
    );
    if let Some(w) = w {
        if let Some(icon) = &w.skin_icon {
            let ir = Rect::from_center_size(
                egui::pos2(r.center().x, r.min.y + 38.0),
                Vec2::new(CARD_W - 24.0, 64.0),
            );
            hq(icon.as_str()).fit_to_exact_size(ir.size()).paint_at(ui, ir);
        }
        if let Some(b) = &w.buddy_icon {
            let br = Rect::from_min_size(egui::pos2(r.max.x - 34.0, r.max.y - 52.0), Vec2::splat(26.0));
            hq(b.as_str()).fit_to_exact_size(br.size()).paint_at(ui, br);
        }
        let tip = if w.buddy_icon.is_some() {
            format!("{} • {buddy_tip}", w.skin_name)
        } else {
            w.skin_name.clone()
        };
        resp.on_hover_text(tip);
    }
    ui.painter().text(
        egui::pos2(r.min.x + 12.0, r.max.y - 13.0),
        Align2::LEFT_CENTER,
        label.to_uppercase(),
        FontId::new(11.0, bold_family()),
        MUTED,
    );
}

/// Dönüş: pencere kapatılsın mı.
fn skins_view(ui: &mut egui::Ui, p: &Player, t: &T, size: Vec2) -> bool {
    let mut close = false;
    let (name, tag) = split_name(&p.name);

    // Başlık
    let head_h = 64.0;
    let (hr, _) = ui.allocate_exact_size(Vec2::new(size.x, head_h), Sense::hover());
    let painter = ui.painter();
    painter.hline(hr.x_range(), hr.max.y, Stroke::new(1.0, BORDER));
    let g = painter.layout_no_wrap(name.to_string(), FontId::new(20.0, bold_family()), FG);
    let gw = g.size().x;
    painter.galley(egui::pos2(hr.min.x + 24.0, hr.min.y + 10.0), g, FG);
    painter.text(
        egui::pos2(hr.min.x + 24.0 + gw + 8.0, hr.min.y + 22.0),
        Align2::LEFT_CENTER,
        tag,
        FontId::proportional(13.0),
        MUTED,
    );
    painter.text(
        egui::pos2(hr.min.x + 24.0, hr.min.y + 46.0),
        Align2::LEFT_CENTER,
        t.weapon_skins.to_uppercase(),
        FontId::new(11.0, bold_family()),
        PRIMARY,
    );
    let xr = Rect::from_center_size(egui::pos2(hr.max.x - 30.0, hr.min.y + 32.0), Vec2::splat(32.0));
    let xresp = ui.interact(xr, ui.id().with("skins_close"), Sense::click());
    ui.painter().rect(
        xr,
        8,
        if xresp.hovered() { PRIMARY } else { Color32::TRANSPARENT },
        Stroke::new(1.0, if xresp.hovered() { PRIMARY } else { BORDER }),
        StrokeKind::Inside,
    );
    ui.painter().text(xr.center(), Align2::CENTER_CENTER, "✕", FontId::proportional(13.0), FG);
    if xresp.clicked() {
        close = true;
    }

    // İçerik
    let body_h = size.y - head_h;
    let by_name: HashMap<String, &Weapon> = p.weapons.iter().map(|w| (w.weapon.to_lowercase(), w)).collect();
    egui::ScrollArea::vertical()
        .max_height(body_h)
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.add_space(18.0);
            ui.horizontal_top(|ui| {
                ui.add_space(24.0);
                ui.spacing_mut().item_spacing = Vec2::new(18.0, 0.0);
                if by_name.is_empty() {
                    ui.vertical(|ui| {
                        ui.set_width(size.x - 48.0 - CARD_W - 40.0);
                        ui.add_space(20.0);
                        ui.label(RichText::new(t.skins_empty).size(13.0).color(MUTED));
                    });
                } else {
                    let cols: [&[usize]; 4] = [&[0], &[1, 2, 4], &[3], &[5, 6]];
                    for col in cols {
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing = Vec2::new(0.0, 10.0);
                            ui.set_width(CARD_W);
                            for &gi in col {
                                ui.add_space(2.0);
                                let (hr, _) = ui.allocate_exact_size(Vec2::new(CARD_W, 16.0), Sense::hover());
                                ui.painter().text(
                                    hr.center(),
                                    Align2::CENTER_CENTER,
                                    t.cats[gi],
                                    FontId::new(11.0, bold_family()),
                                    MUTED,
                                );
                                for nm in WEAPON_GROUPS[gi] {
                                    weapon_card(ui, nm, by_name.get(&nm.to_lowercase()).copied(), t.buddy);
                                }
                                ui.add_space(8.0);
                            }
                        });
                    }
                }
                // Oyuncu kartı
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(0.0, 10.0);
                    ui.set_width(CARD_W);
                    ui.add_space(2.0);
                    let (hr, _) = ui.allocate_exact_size(Vec2::new(CARD_W, 16.0), Sense::hover());
                    ui.painter().text(
                        hr.center(),
                        Align2::CENTER_CENTER,
                        t.player_card,
                        FontId::new(11.0, bold_family()),
                        MUTED,
                    );
                    let csize = Vec2::new(CARD_W, CARD_W * 640.0 / 268.0);
                    let (r, _) = ui.allocate_exact_size(csize, Sense::hover());
                    ui.painter().rect(r, 8, BG, Stroke::new(1.0, BORDER), StrokeKind::Inside);
                    if let Some(c) = &p.player_card {
                        let url = format!("https://media.valorant-api.com/playercards/{c}/largeart.png");
                        hq(url).fit_to_exact_size(csize).corner_radius(8).paint_at(ui, r);
                    }
                    if let Some(l) = p.level.filter(|l| *l > 0) {
                        let g = ui.painter().layout_no_wrap(l.to_string(), FontId::new(12.0, bold_family()), GOLD);
                        let br = Rect::from_center_size(
                            egui::pos2(r.center().x, r.min.y + 18.0),
                            g.size() + Vec2::new(22.0, 8.0),
                        );
                        ui.painter().rect(br, 12, alpha(BG, 225), Stroke::new(1.0, GOLD), StrokeKind::Inside);
                        ui.painter().galley(br.center() - g.size() / 2.0, g, GOLD);
                    }
                    grad_v(
                        ui.painter(),
                        Rect::from_min_max(egui::pos2(r.min.x, r.max.y - 50.0), r.max),
                        alpha(BG, 0),
                        alpha(BG, 240),
                    );
                    ui.painter().text(
                        egui::pos2(r.center().x, r.max.y - 16.0),
                        Align2::CENTER_CENTER,
                        name,
                        FontId::new(13.0, bold_family()),
                        FG,
                    );
                });
                ui.add_space(24.0);
            });
            ui.add_space(24.0);
        });
    close
}

/// Küçültülerek çizilen büyük görseller için mipmap'li (keskin) doku.
fn hq<'a>(src: impl Into<egui::ImageSource<'a>>) -> egui::Image<'a> {
    egui::Image::new(src).texture_options(egui::TextureOptions {
        magnification: egui::TextureFilter::Linear,
        minification: egui::TextureFilter::Linear,
        wrap_mode: egui::TextureWrapMode::ClampToEdge,
        mipmap_mode: Some(egui::TextureFilter::Linear),
    })
}

fn icon_button(ui: &mut egui::Ui, icon: &str, active: bool) -> egui::Response {
    let (r, resp) = ui.allocate_exact_size(Vec2::splat(34.0), Sense::click());
    let hov = resp.hovered();
    ui.painter().rect(
        r,
        8,
        if active || hov { MUTED_BG } else { Color32::TRANSPARENT },
        Stroke::new(1.0, BORDER),
        StrokeKind::Inside,
    );
    ui.painter().text(
        r.center(),
        Align2::CENTER_CENTER,
        icon,
        FontId::proportional(16.0),
        if active || hov { FG } else { MUTED },
    );
    resp
}

/// iOS tarzı aç/kapa anahtarı.
fn toggle(ui: &mut egui::Ui, on: &mut bool) -> egui::Response {
    let (r, mut resp) = ui.allocate_exact_size(Vec2::new(42.0, 24.0), Sense::click());
    if resp.clicked() {
        *on = !*on;
        resp.mark_changed();
    }
    let k = ui.ctx().animate_bool_responsive(resp.id, *on);
    let off_c = Color32::from_rgb(55, 60, 80);
    let mix = |a: u8, b: u8| (a as f32 + (b as f32 - a as f32) * k) as u8;
    let fill = Color32::from_rgb(mix(off_c.r(), PRIMARY.r()), mix(off_c.g(), PRIMARY.g()), mix(off_c.b(), PRIMARY.b()));
    ui.painter().rect_filled(r, 12, fill);
    let x = egui::lerp((r.min.x + 12.0)..=(r.max.x - 12.0), k);
    ui.painter().circle_filled(egui::pos2(x, r.center().y), 9.0, FG);
    resp
}

impl SettingsDraft {
    fn new(cfg: Config) -> SettingsDraft {
        SettingsDraft { port_text: cfg.port.to_string(), cfg, show_key: false, error: None }
    }
}

/// Başlık + açıklama solda, kontrol sağda olan bir ayar satırı.
fn setting_row(ui: &mut egui::Ui, title: &str, hint: &str, control: impl FnOnce(&mut egui::Ui)) {
    ui.horizontal(|ui| {
        let w = ui.available_width();
        ui.vertical(|ui| {
            ui.set_width(w - 70.0);
            ui.label(RichText::new(title).size(14.5).family(bold_family()).color(FG));
            ui.add_space(2.0);
            ui.label(RichText::new(hint).size(12.5).color(MUTED));
        });
        ui.with_layout(Layout::right_to_left(Align::Center), control);
    });
}

fn text_field(ui: &mut egui::Ui, text: &mut String, width: f32, password: bool, hint: &str) -> egui::Response {
    egui::Frame::new()
        .fill(BG)
        .stroke(Stroke::new(1.0, Color32::from_rgb(52, 57, 76)))
        .corner_radius(8)
        .inner_margin(Margin::symmetric(10, 7))
        .show(ui, |ui| {
            ui.add(
                egui::TextEdit::singleline(text)
                    .password(password)
                    .frame(egui::Frame::NONE)
                    .hint_text(RichText::new(hint).color(Color32::from_gray(110)))
                    .font(FontId::proportional(13.5))
                    .desired_width(width),
            )
        })
        .inner
}

impl App {
    fn settings_window(&mut self, ctx: &egui::Context, t: &T) {
        let Some(mut d) = self.settings.take() else { return };
        let lan_url = self.shared.lan_url.lock().ok().and_then(|u| u.clone());
        let width = 500.0;
        let mut close = false;
        let mut save = false;
        let mut copied: Option<String> = None;
        egui::Window::new("settings_window")
            .title_bar(false)
            .collapsible(false)
            .resizable(false)
            .fixed_size(Vec2::new(width, 0.0))
            .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
            .frame(
                egui::Frame::new()
                    .fill(CARD)
                    .stroke(Stroke::new(1.0, Color32::from_rgb(45, 50, 68)))
                    .corner_radius(14)
                    .inner_margin(Margin::same(24))
                    .shadow(egui::epaint::Shadow {
                        offset: [0, 12],
                        blur: 40,
                        spread: 0,
                        color: Color32::from_black_alpha(140),
                    }),
            )
            .show(ctx, |ui| {
                ui.set_width(width - 48.0);
                ui.spacing_mut().item_spacing = Vec2::new(8.0, 4.0);
                ui.horizontal(|ui| {
                    ui.label(RichText::new(t.settings).size(20.0).family(bold_family()).color(FG));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if icon_button(ui, "✕", false).clicked() {
                            close = true;
                        }
                    });
                });
                ui.add_space(14.0);

                // Henrik anahtarı
                ui.label(RichText::new(t.henrik_key).size(14.5).family(bold_family()).color(FG));
                ui.add_space(2.0);
                ui.label(RichText::new(t.henrik_hint).size(12.5).color(MUTED));
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    let bw = 76.0;
                    let fw = ui.available_width() - bw - 30.0;
                    text_field(ui, &mut d.cfg.henrik_key, fw, !d.show_key, "HDEV-xxxxxxxx-...");
                    let label = if d.show_key { t.hide } else { t.show };
                    let b = egui::Button::new(RichText::new(label).size(12.5).color(FG))
                        .fill(MUTED_BG)
                        .stroke(Stroke::new(1.0, BORDER))
                        .corner_radius(8)
                        .min_size(Vec2::new(bw, 32.0));
                    if ui.add(b).clicked() {
                        d.show_key = !d.show_key;
                    }
                });

                let sep = |ui: &mut egui::Ui| {
                    ui.add_space(12.0);
                    let (r, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0), Sense::hover());
                    ui.painter().hline(r.x_range(), r.center().y, Stroke::new(1.0, Color32::from_rgb(40, 45, 62)));
                    ui.add_space(12.0);
                };
                sep(ui);
                setting_row(ui, t.rpc, t.rpc_hint, |ui| {
                    toggle(ui, &mut d.cfg.discord_rpc);
                });
                sep(ui);
                setting_row(ui, t.peak_act, t.peak_act_hint, |ui| {
                    toggle(ui, &mut d.cfg.peak_rank_act);
                });
                sep(ui);
                setting_row(ui, t.lan, t.lan_hint, |ui| {
                    toggle(ui, &mut d.cfg.lan_panel);
                });
                if d.cfg.lan_panel {
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(t.port).size(13.0).color(MUTED));
                        text_field(ui, &mut d.port_text, 60.0, false, "1100");
                        if let Some(url) = &lan_url {
                            ui.add_space(6.0);
                            ui.label(RichText::new(t.lan_open).size(12.5).color(MUTED));
                            let link = ui.add(
                                egui::Label::new(RichText::new(url).size(13.0).family(bold_family()).color(TEAM_A))
                                    .sense(Sense::click()),
                            );
                            if link.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                                ui.ctx().copy_text(url.clone());
                                copied = Some(url.clone());
                            }
                        }
                    });
                }

                ui.add_space(18.0);
                if let Some(e) = &d.error {
                    ui.label(RichText::new(e).size(12.5).color(NEGATIVE));
                    ui.add_space(6.0);
                }
                ui.horizontal(|ui| {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let save_b = egui::Button::new(
                            RichText::new(t.save).size(13.5).family(bold_family()).color(Color32::WHITE),
                        )
                        .fill(PRIMARY)
                        .corner_radius(8)
                        .min_size(Vec2::new(96.0, 34.0));
                        if ui.add(save_b).clicked() {
                            save = true;
                        }
                        let cancel_b = egui::Button::new(RichText::new(t.cancel).size(13.5).color(FG))
                            .fill(Color32::TRANSPARENT)
                            .stroke(Stroke::new(1.0, Color32::from_rgb(52, 57, 76)))
                            .corner_radius(8)
                            .min_size(Vec2::new(86.0, 34.0));
                        if ui.add(cancel_b).clicked() {
                            close = true;
                        }
                    });
                });
            });

        if let Some(url) = copied {
            self.show_toast(format!("{}{url}", t.copied));
        }
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            close = true;
        }
        if save {
            match d.port_text.trim().parse::<u16>() {
                Ok(p) if p >= 1024 => d.cfg.port = p,
                _ if !d.cfg.lan_panel => {}
                _ => {
                    d.error = Some(t.bad_port.to_string());
                    self.settings = Some(d);
                    return;
                }
            }
            d.cfg.henrik_key = d.cfg.henrik_key.trim().to_string();
            d.cfg.lang = self.shared.lang();
            if let Ok(mut c) = self.shared.cfg.lock() {
                *c = d.cfg.clone();
            }
            d.cfg.save();
            if let Some(r) = self.shared.rpc.lock().ok().and_then(|r| r.clone()) {
                r.set_enabled(d.cfg.discord_rpc);
            }
            if let Err(e) = crate::lan::apply(&self.shared, d.cfg.lan_panel, d.cfg.port) {
                d.error = Some(e);
                self.settings = Some(d);
                return;
            }
            self.show_toast(t.saved.to_string());
            return;
        }
        if !close {
            self.settings = Some(d);
        }
    }
}
