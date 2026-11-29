#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod config;
mod consts;
mod data;
mod demo;
mod imgcache;
mod lan;
mod loadouts;
mod model;
mod names;
mod premades;
mod presence;
mod rank;
mod riot;
mod rpc;
mod stats;
mod ui;
mod util;
mod worker;

use eframe::egui;

const APP_TITLE: &str = "Valorant Decloak";

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Uygulama zaten açıksa onun penceresini öne getirir ve `false` döner.
/// Dönen mutex handle'ı süreç boyunca açık kalır (Windows süreç bitince kapatır).
fn single_instance() -> bool {
    use windows_sys::Win32::Foundation::{GetLastError, ERROR_ALREADY_EXISTS};
    use windows_sys::Win32::System::Threading::CreateMutexW;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        FindWindowW, SetForegroundWindow, ShowWindow, SW_RESTORE,
    };
    let name = wide("Local\\ValorantDecloakSingleInstance");
    // SAFETY: geçerli, sıfırla biten UTF-16 ad; güvenlik özniteliği yok.
    let handle = unsafe { CreateMutexW(std::ptr::null(), 0, name.as_ptr()) };
    if handle.is_null() {
        return true; // mutex oluşturulamadıysa engelleme
    }
    // SAFETY: CreateMutexW hemen önce çağrıldı.
    if unsafe { GetLastError() } != ERROR_ALREADY_EXISTS {
        return true;
    }
    let title = wide(APP_TITLE);
    // SAFETY: başlıkla pencere arar; bulunamazsa null döner.
    unsafe {
        let hwnd = FindWindowW(std::ptr::null(), title.as_ptr());
        if !hwnd.is_null() {
            ShowWindow(hwnd, SW_RESTORE);
            SetForegroundWindow(hwnd);
        }
    }
    false
}

fn main() -> eframe::Result {
    let demo = std::env::args().any(|a| a == "--demo");
    if !demo && !single_instance() {
        return Ok(());
    }
    util::init_log();
    util::log(format!("Valorant Decloak v{}", consts::VERSION));
    let cfg = config::Config::load();
    let shared = model::Shared::new(&cfg);

    if demo {
        let shared = shared.clone();
        std::thread::spawn(move || demo::run(shared));
    } else {
        let shared = shared.clone();
        std::thread::spawn(move || worker::run(shared));
    }
    if cfg.lan_panel {
        let _ = lan::apply(&shared, true, cfg.port);
    }

    let icon = eframe::icon_data::from_png_bytes(include_bytes!("../../assets/Logo.png")).ok();
    let mut viewport = egui::ViewportBuilder::default()
        .with_title(APP_TITLE)
        .with_inner_size([1280.0, 860.0])
        .with_min_inner_size([640.0, 420.0]);
    if let Some(i) = icon {
        viewport = viewport.with_icon(i);
    }
    let options = eframe::NativeOptions { viewport, ..Default::default() };
    eframe::run_native(
        APP_TITLE,
        options,
        Box::new(|cc| Ok(Box::new(ui::App::new(cc, shared)))),
    )
}
