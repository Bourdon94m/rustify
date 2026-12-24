use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, Sender};

use rust_glass::prelude::*;

const SIDE: u32 = 300;

pub(crate) struct ArtCache {
    entries: HashMap<String, ImageId>,
    pending: HashSet<String>,
    bytes: HashMap<String, Vec<u8>>,
    tx: Sender<(String, Vec<u8>)>,
    rx: Receiver<(String, Vec<u8>)>,
}

impl ArtCache {
    pub fn new() -> Self {
        let (tx, rx) = std::sync::mpsc::channel();
        Self {
            entries: HashMap::new(),
            pending: HashSet::new(),
            bytes: HashMap::new(),
            tx,
            rx,
        }
    }

    pub fn get(&self, url: &str) -> Option<ImageId> {
        self.entries.get(url).copied()
    }

    pub fn get_bytes(&self, url: &str) -> Option<&Vec<u8>> {
        self.bytes.get(url)
    }

    pub fn has_pending(&self) -> bool {
        !self.pending.is_empty()
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn request(&mut self, urls: Vec<String>, cache_dir: Option<PathBuf>) {
        let total = urls.len();
        let needed: Vec<String> = urls
            .into_iter()
            .filter(|url| !self.entries.contains_key(url) && !self.pending.contains(url))
            .collect();
        if needed.is_empty() {
            log::info!("[art-cache] request: all {total} urls already cached/pending");
            return;
        }
        log::info!("[art-cache] request: {} new urls (of {total})", needed.len());
        for url in &needed {
            self.pending.insert(url.clone());
        }
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let mut need_network = Vec::new();
            for url in needed {
                let cache_file =
                    cache_dir.as_ref().map(|d| d.join(super::img_cache_key(&url)));
                if let Some(bytes) = cache_file.as_ref().and_then(|f| std::fs::read(f).ok()) {
                    let _ = tx.send((url, bytes));
                } else {
                    need_network.push(url);
                }
            }
            if !need_network.is_empty() {
                let rt = tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build()
                    .unwrap();
                for url in need_network {
                    let cache_file =
                        cache_dir.as_ref().map(|d| d.join(super::img_cache_key(&url)));
                    if let Ok(resp_bytes) = rt.block_on(async {
                        let resp = reqwest::get(&url).await?;
                        resp.bytes().await
                    }) {
                        let bytes = resp_bytes.to_vec();
                        if let Some(f) = &cache_file {
                            let _ = std::fs::write(f, &bytes);
                        }
                        let _ = tx.send((url, bytes));
                    }
                }
            }
        });
    }

    pub fn poll(&mut self, ctx: &mut Context) -> bool {
        let mut got = false;
        let mut count = 0u32;
        loop {
            match self.rx.try_recv() {
                Ok((url, data)) => {
                    self.pending.remove(&url);
                    if let Ok(img) = image::load_from_memory(&data) {
                        let square = img
                            .resize_to_fill(SIDE, SIDE, image::imageops::FilterType::Triangle)
                            .into_rgba8();
                        let id = ctx.add_image(SIDE, SIDE, square.into_raw());
                        self.entries.insert(url.clone(), id);
                    }
                    self.bytes.insert(url, data);
                    got = true;
                    count += 1;
                    if count >= 32 {
                        break;
                    }
                }
                Err(_) => break,
            }
        }
        if got {
            log::info!("[art-cache] poll: loaded {count} images, total cached: {}", self.entries.len());
            ctx.request_relayout();
        }
        got
    }

    pub fn clear(&mut self, ctx: &mut Context) {
        for id in self.entries.values() {
            ctx.remove_image(*id);
        }
        self.entries.clear();
        self.pending.clear();
        self.bytes.clear();
        let (tx, rx) = std::sync::mpsc::channel();
        self.tx = tx;
        self.rx = rx;
    }

    pub fn request_all_visible(&mut self, rustify: &VisibleData, cache_dir: Option<PathBuf>) {
        let mut urls = Vec::new();
        if let Some(data) = &rustify.home {
            for section in &data.sections {
                for card in &section.cards {
                    if let Some(url) = card.art.pick(640) {
                        urls.push(url);
                    }
                }
            }
        }
        for t in rustify.search_results {
            if let Some(url) = &t.art_url {
                urls.push(url.clone());
            }
        }
        if let Some(lib) = &rustify.library {
            for item in &lib.items {
                if let Some(url) = item.art.pick(640) {
                    urls.push(url);
                }
            }
        }
        if let Some(cards) = &rustify.browse {
            for card in cards.iter() {
                if let Some(url) = card.art.pick(640) {
                    urls.push(url);
                }
            }
        }
        if let Some(recents) = &rustify.recents {
            for item in &recents.items {
                if let Some(url) = item.art.pick(640) {
                    urls.push(url);
                }
            }
        }
        if !urls.is_empty() {
            self.request(urls, cache_dir);
        }
    }
}

pub(crate) struct VisibleData<'a> {
    pub home: Option<&'a rustify_core::catalog::HomeData>,
    pub search_results: &'a [crate::streaming::OnlineTrack],
    pub library: Option<&'a rustify_core::catalog::LibraryV3>,
    pub browse: Option<&'a Vec<rustify_core::catalog::BrowseCard>>,
    pub recents: Option<&'a rustify_core::catalog::RecentsPage>,
}
