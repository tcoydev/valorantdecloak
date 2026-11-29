use std::fs::{File, OpenOptions};
use std::io::Write;
use std::sync::{Mutex, OnceLock};
use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::Value;

static LOG_FILE: OnceLock<Mutex<Option<File>>> = OnceLock::new();

pub fn init_log() {
    let _ = std::fs::create_dir_all("logs");
    let f = OpenOptions::new()
        .create(true)
        .append(true)
        .open("logs/decloak.log")
        .ok();
    let _ = LOG_FILE.set(Mutex::new(f));
}

pub fn log(msg: impl AsRef<str>) {
    let line = format!("[{}] {}\n", now_secs(), msg.as_ref());
    if let Some(m) = LOG_FILE.get() {
        if let Ok(mut g) = m.lock() {
            if let Some(f) = g.as_mut() {
                let _ = f.write_all(line.as_bytes());
            }
        }
    }
}

pub fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

pub fn sleep(secs: f64) {
    std::thread::sleep(std::time::Duration::from_millis((secs * 1000.0) as u64));
}

/// String field or "".
pub fn gs(v: &Value, k: &str) -> String {
    v.get(k).and_then(|x| x.as_str()).unwrap_or("").to_string()
}

pub fn local_appdata() -> String {
    std::env::var("LOCALAPPDATA").unwrap_or_default()
}

/// VALORANT oyun süreci çalışıyor mu? (Riot Client tek başına açıkken false.)
pub fn valorant_running() -> bool {
    use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS,
    };
    const TARGET: &str = "valorant-win64-shipping.exe";
    // SAFETY: anlık görüntü handle'ı yalnızca bu fonksiyonda kullanılıp kapatılır;
    // PROCESSENTRY32W, dwSize doldurularak API'nin beklediği biçimde verilir.
    unsafe {
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snap == INVALID_HANDLE_VALUE {
            return true; // tespit edemiyorsak çalışıyor varsay
        }
        let mut e: PROCESSENTRY32W = std::mem::zeroed();
        e.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
        let mut found = false;
        let mut ok = Process32FirstW(snap, &mut e) != 0;
        while ok {
            let len = e.szExeFile.iter().position(|&c| c == 0).unwrap_or(e.szExeFile.len());
            if String::from_utf16_lossy(&e.szExeFile[..len]).eq_ignore_ascii_case(TARGET) {
                found = true;
                break;
            }
            ok = Process32NextW(snap, &mut e) != 0;
        }
        CloseHandle(snap);
        found
    }
}

/// `%LOCALAPPDATA%\ValorantDecloak\cache\{sub}` (yoksa oluşturur).
pub fn cache_dir(sub: &str) -> std::path::PathBuf {
    let base = local_appdata();
    let root = if base.is_empty() {
        std::path::PathBuf::from("cache")
    } else {
        std::path::Path::new(&base).join("ValorantDecloak").join("cache")
    };
    let dir = root.join(sub);
    let _ = std::fs::create_dir_all(&dir);
    dir
}
