//! Resimler için disk önbellekli egui bayt yükleyicisi.
//!
//! valorant-api görselleri (ajan, kart, skin, harita...) uuid'li ve değişmez
//! adreslerde durur; ilk indirmeden sonra diskten okunur, açılış hızlanır.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{mpsc, Arc, Mutex};
use std::task::Poll;
use std::time::{Duration, SystemTime};

use eframe::egui::{
    self,
    load::{Bytes, BytesLoadResult, BytesLoader, BytesPoll, LoadError},
};

use crate::riot::http_client;
use crate::util::{cache_dir, log};

type Entry = Poll<Result<Arc<[u8]>, String>>;

/// 60 günden eski, kullanılmayan dosyalar açılışta silinir.
const MAX_AGE: Duration = Duration::from_secs(60 * 24 * 3600);

type Job = Box<dyn FnOnce() + Send>;

/// Aynı anda en fazla bu kadar indirme/okuma.
const WORKERS: usize = 8;

pub struct DiskImageLoader {
    dir: PathBuf,
    http: reqwest::blocking::Client,
    cache: Arc<Mutex<HashMap<String, Entry>>>,
    jobs: Mutex<mpsc::Sender<Job>>,
}

impl DiskImageLoader {
    pub const ID: &'static str = egui::generate_loader_id!(DiskImageLoader);

    pub fn new() -> DiskImageLoader {
        let dir = cache_dir("img");
        let d = dir.clone();
        std::thread::spawn(move || prune(&d));
        let (tx, rx) = mpsc::channel::<Job>();
        let rx = Arc::new(Mutex::new(rx));
        for _ in 0..WORKERS {
            let rx = rx.clone();
            std::thread::spawn(move || loop {
                let job = match rx.lock() {
                    Ok(r) => r.recv(),
                    Err(_) => return,
                };
                match job {
                    Ok(f) => f(),
                    Err(_) => return,
                }
            });
        }
        DiskImageLoader {
            dir,
            http: http_client(false, 20),
            cache: Default::default(),
            jobs: Mutex::new(tx),
        }
    }

    fn submit(&self, job: Job) {
        if let Ok(tx) = self.jobs.lock() {
            let _ = tx.send(job);
        }
    }

    fn path_for(&self, uri: &str) -> PathBuf {
        let rest = uri.split_once("://").map(|x| x.1).unwrap_or(uri);
        let rest = rest.split(['?', '#']).next().unwrap_or(rest);
        let safe: String = rest
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() || c == '.' || c == '-' { c } else { '_' })
            .collect();
        self.dir.join(safe)
    }
}

fn prune(dir: &PathBuf) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    let now = SystemTime::now();
    let mut removed = 0;
    for e in entries.flatten() {
        let old = e
            .metadata()
            .and_then(|m| m.accessed().or_else(|_| m.modified()))
            .ok()
            .and_then(|t| now.duration_since(t).ok())
            .is_some_and(|age| age > MAX_AGE);
        if old && std::fs::remove_file(e.path()).is_ok() {
            removed += 1;
        }
    }
    if removed > 0 {
        log(format!("resim önbelleği: {removed} eski dosya silindi"));
    }
}

impl BytesLoader for DiskImageLoader {
    fn id(&self) -> &str {
        Self::ID
    }

    fn load(&self, ctx: &egui::Context, uri: &str) -> BytesLoadResult {
        if !(uri.starts_with("https://") || uri.starts_with("http://")) {
            return Err(LoadError::NotSupported);
        }
        {
            let mut cache = self.cache.lock().map_err(|_| LoadError::Loading("kilit".into()))?;
            match cache.get(uri) {
                Some(Poll::Ready(Ok(b))) => {
                    return Ok(BytesPoll::Ready { size: None, bytes: Bytes::Shared(b.clone()), mime: None });
                }
                Some(Poll::Ready(Err(e))) => return Err(LoadError::Loading(e.clone())),
                Some(Poll::Pending) => return Ok(BytesPoll::Pending { size: None }),
                None => {
                    cache.insert(uri.to_string(), Poll::Pending);
                }
            }
        }
        let path = self.path_for(uri);
        let (uri, http, cache, ctx) = (uri.to_string(), self.http.clone(), self.cache.clone(), ctx.clone());
        self.submit(Box::new(move || {
            let result = match std::fs::read(&path) {
                Ok(b) if !b.is_empty() => Ok(b),
                _ => match http.get(&uri).send().and_then(|r| r.error_for_status()).and_then(|r| r.bytes()) {
                    Ok(b) => {
                        let tmp = path.with_extension("part");
                        if std::fs::write(&tmp, &b).is_ok() {
                            let _ = std::fs::rename(&tmp, &path);
                        }
                        Ok(b.to_vec())
                    }
                    Err(e) => Err(format!("{uri}: {e}")),
                },
            };
            let repaint = match cache.lock() {
                Ok(mut c) => match c.get_mut(&uri) {
                    Some(entry) => {
                        *entry = Poll::Ready(result.map(Arc::from));
                        true
                    }
                    None => false,
                },
                Err(_) => false,
            };
            if repaint {
                ctx.request_repaint();
            }
        }));
        Ok(BytesPoll::Pending { size: None })
    }

    fn forget(&self, uri: &str) {
        if let Ok(mut c) = self.cache.lock() {
            c.remove(uri);
        }
    }

    fn forget_all(&self) {
        if let Ok(mut c) = self.cache.lock() {
            c.clear();
        }
    }

    fn byte_size(&self) -> usize {
        self.cache
            .lock()
            .map(|c| {
                c.values()
                    .map(|e| match e {
                        Poll::Ready(Ok(b)) => b.len(),
                        _ => 0,
                    })
                    .sum()
            })
            .unwrap_or(0)
    }

    fn has_pending(&self) -> bool {
        self.cache.lock().map(|c| c.values().any(|e| e.is_pending())).unwrap_or(false)
    }
}
