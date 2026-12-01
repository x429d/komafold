use crate::core::archive::ArchiveStore;
use crate::core::macos_native;
use crate::models::{PageRenderQuality, PageSource};
use rune::{ImageCache, Pixels, Waker};
use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::{Arc, Condvar, Mutex, OnceLock};

pub struct PageImageLoader;

impl PageImageLoader {
    pub fn prepare(sources: &[PageSource]) {
        ArchiveStore::shared().prepare(sources);
    }

    pub fn pixel_size(source: &PageSource) -> Option<[f32; 2]> {
        match source {
            PageSource::ImageFile(path) => macos_native::pixel_size_path(path),
            PageSource::ArchiveEntry { .. } => {
                let data = ArchiveStore::shared().image_data(source).ok()?;
                macos_native::pixel_size_bytes(&data)
            }
            PageSource::PdfPage { pdf, page_index } => {
                macos_native::pdf_page_size(pdf, *page_index)
            }
        }
    }

    pub fn decode_rgba(
        source: &PageSource,
        quality: PageRenderQuality,
    ) -> Result<(u32, u32, Vec<u8>), String> {
        match source {
            PageSource::ImageFile(path) => macos_native::decode_path(path)
                .ok_or_else(|| format!("Cannot decode {}", path.display())),
            PageSource::ArchiveEntry { .. } => {
                let data = ArchiveStore::shared()
                    .image_data(source)
                    .map_err(|e| e.to_string())?;
                macos_native::decode_bytes(&data)
                    .ok_or_else(|| format!("Cannot decode {}", source.display_name()))
            }
            PageSource::PdfPage { pdf, page_index } => {
                macos_native::pdf_page_image(pdf, *page_index, quality)
                    .ok_or_else(|| format!("Cannot render PDF {}", pdf.display()))
            }
        }
    }

    pub fn thumbnail_rgba(source: &PageSource, max_pixel: u32) -> Option<(u32, u32, Vec<u8>)> {
        match source {
            PageSource::ImageFile(path) => macos_native::thumbnail_path(path, max_pixel),
            PageSource::ArchiveEntry { .. } => {
                let data = ArchiveStore::shared().image_data(source).ok()?;
                macos_native::thumbnail_bytes(&data, max_pixel)
            }
            PageSource::PdfPage { pdf, page_index } => {
                macos_native::pdf_page_thumbnail(pdf, *page_index, max_pixel)
            }
        }
    }
}

/// Thread pool with bounded concurrency for thumbnail and page decoding.
struct DecodeWorkerPool {
    queue: Mutex<VecDeque<Box<dyn FnOnce() + Send>>>,
    cv: Condvar,
}

impl DecodeWorkerPool {
    fn new(threads: usize, name_prefix: &'static str) -> Arc<Self> {
        let pool = Arc::new(Self {
            queue: Mutex::new(VecDeque::new()),
            cv: Condvar::new(),
        });
        for idx in 0..threads.max(1) {
            let p = Arc::clone(&pool);
            let _ = std::thread::Builder::new()
                .name(format!("{name_prefix}-{idx}"))
                .spawn(move || {
                    loop {
                        let job = {
                            let mut guard = p.queue.lock().unwrap_or_else(|e| e.into_inner());
                            while guard.is_empty() {
                                guard = p.cv.wait(guard).unwrap_or_else(|e| e.into_inner());
                            }
                            guard.pop_front()
                        };
                        if let Some(job) = job {
                            job();
                        }
                    }
                });
        }
        pool
    }

    fn spawn(&self, f: impl FnOnce() + Send + 'static) {
        let mut guard = self.queue.lock().unwrap_or_else(|e| e.into_inner());
        guard.push_back(Box::new(f));
        self.cv.notify_one();
    }

    fn spawn_front(&self, f: impl FnOnce() + Send + 'static) {
        let mut guard = self.queue.lock().unwrap_or_else(|e| e.into_inner());
        guard.push_front(Box::new(f));
        self.cv.notify_one();
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ThumbnailState {
    Loading,
    Ready([u32; 2]),
    Failed,
}

struct ThumbEntry {
    pixels: Pixels,
    state: ThumbnailState,
    cost_bytes: usize,
    last_used: u64,
}

/// Asynchronous thumbnail cache for library covers and scrubber previews.
pub struct ThumbnailProvider {
    entries: Mutex<HashMap<String, ThumbEntry>>,
    in_flight: Mutex<HashSet<String>>,
    tick: Mutex<u64>,
    pool: Arc<DecodeWorkerPool>,
    image_cache: Mutex<Option<ImageCache>>,
    waker: Mutex<Option<Waker>>,
}

impl ThumbnailProvider {
    const MAX_ENTRIES: usize = 500;
    const MAX_BYTES: usize = 160 * 1024 * 1024;

    pub fn shared() -> &'static Self {
        static INST: OnceLock<ThumbnailProvider> = OnceLock::new();
        INST.get_or_init(|| ThumbnailProvider {
            entries: Mutex::new(HashMap::new()),
            in_flight: Mutex::new(HashSet::new()),
            tick: Mutex::new(0),
            pool: DecodeWorkerPool::new(4, "komafold-thumb"),
            image_cache: Mutex::new(None),
            waker: Mutex::new(None),
        })
    }

    pub fn set_waker(&self, waker: Waker) {
        *self.image_cache.lock().unwrap_or_else(|e| e.into_inner()) =
            Some(ImageCache::new(waker.clone()));
        *self.waker.lock().unwrap_or_else(|e| e.into_inner()) = Some(waker);
    }

    pub fn request(&self, source: &PageSource, max_pixel: u32) -> (Pixels, ThumbnailState) {
        let px = max_pixel.max(64);
        let key = format!("{}#{px}", source.cache_key());

        let next_tick = {
            let mut t = self.tick.lock().unwrap_or_else(|e| e.into_inner());
            *t = t.wrapping_add(1);
            *t
        };

        {
            let mut map = self.entries.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(entry) = map.get_mut(&key) {
                entry.last_used = next_tick;
                return (entry.pixels.clone(), entry.state);
            }
            if map.len() >= Self::MAX_ENTRIES
                || map.values().map(|e| e.cost_bytes).sum::<usize>() > Self::MAX_BYTES
            {
                Self::evict_lru(&mut map);
            }
            let pixels = Pixels::new();
            map.insert(
                key.clone(),
                ThumbEntry {
                    pixels: pixels.clone(),
                    state: ThumbnailState::Loading,
                    cost_bytes: 0,
                    last_used: next_tick,
                },
            );
        }

        let should_spawn = {
            let mut inflight = self.in_flight.lock().unwrap_or_else(|e| e.into_inner());
            inflight.insert(key.clone())
        };

        if should_spawn {
            let src = source.clone();
            let key_clone = key.clone();
            self.pool.spawn(move || {
                let provider = ThumbnailProvider::shared();
                let decoded = PageImageLoader::thumbnail_rgba(&src, px);
                {
                    let mut map = provider.entries.lock().unwrap_or_else(|e| e.into_inner());
                    if let Some(entry) = map.get_mut(&key_clone) {
                        match decoded {
                            Some((w, h, rgba)) => {
                                let cost = rgba.len();
                                entry.state = ThumbnailState::Ready([w, h]);
                                entry.cost_bytes = cost;
                                let cache_guard = provider
                                    .image_cache
                                    .lock()
                                    .unwrap_or_else(|e| e.into_inner());
                                if let Some(cache) = cache_guard.as_ref() {
                                    cache.rgba_into(&entry.pixels, w, h, rgba);
                                } else {
                                    entry.pixels.set(w, h, rgba);
                                }
                            }
                            None => {
                                entry.state = ThumbnailState::Failed;
                            }
                        }
                    }
                }
                provider
                    .in_flight
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .remove(&key_clone);
                if let Some(waker) = provider
                    .waker
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .as_ref()
                {
                    waker();
                }
            });
        }

        let map = self.entries.lock().unwrap_or_else(|e| e.into_inner());
        let entry = &map[&key];
        (entry.pixels.clone(), entry.state)
    }

    fn evict_lru(map: &mut HashMap<String, ThumbEntry>) {
        let mut items: Vec<(String, u64, usize)> = map
            .iter()
            .map(|(k, v)| (k.clone(), v.last_used, v.cost_bytes))
            .collect();
        items.sort_by_key(|item| item.1);
        let mut total: usize = items.iter().map(|i| i.2).sum();
        let target_count = (Self::MAX_ENTRIES * 3) / 4;
        let target_bytes = (Self::MAX_BYTES * 3) / 4;
        for (k, _, cost) in items {
            if map.len() <= target_count && total <= target_bytes {
                break;
            }
            if let Some(removed) = map.remove(&k) {
                total = total.saturating_sub(cost);
                drop(removed);
            }
        }
    }
}

/// Header-only metadata probe cache.
pub struct MetadataProbe {
    cache: Mutex<HashMap<PageSource, [f32; 2]>>,
}

impl MetadataProbe {
    pub fn shared() -> &'static Self {
        static INST: OnceLock<MetadataProbe> = OnceLock::new();
        INST.get_or_init(|| MetadataProbe {
            cache: Mutex::new(HashMap::new()),
        })
    }

    pub fn sizes(&self, sources: &[PageSource]) -> HashMap<PageSource, [f32; 2]> {
        let mut result = HashMap::with_capacity(sources.len());
        for source in sources {
            if let Some(cached) = self
                .cache
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .get(source)
                .copied()
            {
                result.insert(source.clone(), cached);
                continue;
            }
            if let Some(size) = PageImageLoader::pixel_size(source)
                && size[0].is_finite()
                && size[1].is_finite()
                && size[0] > 0.0
                && size[1] > 0.0
            {
                self.cache
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .insert(source.clone(), size);
                result.insert(source.clone(), size);
            }
        }
        result
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PageImageState {
    Loading,
    Ready([u32; 2]),
    Failed(String),
}

struct CachedPage {
    pixels: Pixels,
    state: PageImageState,
    cost_bytes: usize,
    last_used: u64,
}

/// Background decoder + bounded cache for full-resolution reader pages.
pub struct ImagePrefetcher {
    cache: Mutex<HashMap<String, CachedPage>>,
    in_flight: Mutex<HashSet<String>>,
    speculative_wanted: Mutex<HashSet<String>>,
    epoch: Mutex<u64>,
    tick: Mutex<u64>,
    pool: Arc<DecodeWorkerPool>,
    image_cache: Mutex<Option<ImageCache>>,
    waker: Mutex<Option<Waker>>,
}

impl ImagePrefetcher {
    const MAX_COUNT: usize = 48;
    const MAX_BYTES: usize = 700 * 1024 * 1024;

    pub fn shared() -> &'static Self {
        static INST: OnceLock<ImagePrefetcher> = OnceLock::new();
        INST.get_or_init(|| {
            let workers = std::thread::available_parallelism()
                .map(|n| n.get().clamp(2, 4))
                .unwrap_or(2);
            ImagePrefetcher {
                cache: Mutex::new(HashMap::new()),
                in_flight: Mutex::new(HashSet::new()),
                speculative_wanted: Mutex::new(HashSet::new()),
                epoch: Mutex::new(0),
                tick: Mutex::new(0),
                pool: DecodeWorkerPool::new(workers, "komafold-page"),
                image_cache: Mutex::new(None),
                waker: Mutex::new(None),
            }
        })
    }

    pub fn set_waker(&self, waker: Waker) {
        *self.image_cache.lock().unwrap_or_else(|e| e.into_inner()) =
            Some(ImageCache::new(waker.clone()));
        *self.waker.lock().unwrap_or_else(|e| e.into_inner()) = Some(waker);
    }

    pub fn key(source: &PageSource, quality: PageRenderQuality) -> String {
        if source.is_pdf() {
            format!("{}|{}", source.cache_key(), quality.cache_suffix())
        } else {
            source.cache_key()
        }
    }

    /// Request a visible page for rendering. Returns the `Pixels` handle and current state.
    pub fn request_visible(
        &self,
        source: &PageSource,
        quality: PageRenderQuality,
    ) -> (Pixels, PageImageState) {
        let key = Self::key(source, quality);
        let next_tick = {
            let mut t = self.tick.lock().unwrap_or_else(|e| e.into_inner());
            *t = t.wrapping_add(1);
            *t
        };

        {
            let mut map = self.cache.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(entry) = map.get_mut(&key) {
                entry.last_used = next_tick;
                return (entry.pixels.clone(), entry.state.clone());
            }
            if map.len() >= Self::MAX_COUNT
                || map.values().map(|e| e.cost_bytes).sum::<usize>() > Self::MAX_BYTES
            {
                Self::evict_lru(&mut map);
            }
            let pixels = Pixels::new();
            map.insert(
                key.clone(),
                CachedPage {
                    pixels: pixels.clone(),
                    state: PageImageState::Loading,
                    cost_bytes: 0,
                    last_used: next_tick,
                },
            );
        }

        self.spawn_decode(source.clone(), quality, key.clone(), false);

        let map = self.cache.lock().unwrap_or_else(|e| e.into_inner());
        let entry = &map[&key];
        (entry.pixels.clone(), entry.state.clone())
    }

    /// If a page is upgrading quality (e.g. PDF high-res zoom), keep showing the
    /// old `Pixels` handle until the new one finishes, so zooming never flashes blank.
    pub fn cached_ready_pixels(
        &self,
        source: &PageSource,
        quality: PageRenderQuality,
    ) -> Option<Pixels> {
        let key = Self::key(source, quality);
        let map = self.cache.lock().unwrap_or_else(|e| e.into_inner());
        map.get(&key).and_then(|e| match e.state {
            PageImageState::Ready(_) => Some(e.pixels.clone()),
            _ => None,
        })
    }

    pub fn update_prefetch_window(&self, sources: &[PageSource]) {
        let wanted: HashSet<String> = sources
            .iter()
            .map(|s| Self::key(s, PageRenderQuality::Standard))
            .collect();
        *self
            .speculative_wanted
            .lock()
            .unwrap_or_else(|e| e.into_inner()) = wanted.clone();

        for source in sources {
            let key = Self::key(source, PageRenderQuality::Standard);
            {
                let mut map = self.cache.lock().unwrap_or_else(|e| e.into_inner());
                if map.contains_key(&key) {
                    continue;
                }
                if map.len() >= Self::MAX_COUNT
                    || map.values().map(|e| e.cost_bytes).sum::<usize>() > Self::MAX_BYTES
                {
                    Self::evict_lru(&mut map);
                }
                map.insert(
                    key.clone(),
                    CachedPage {
                        pixels: Pixels::new(),
                        state: PageImageState::Loading,
                        cost_bytes: 0,
                        last_used: 0,
                    },
                );
            }
            self.spawn_decode(source.clone(), PageRenderQuality::Standard, key, true);
        }
    }

    pub fn release_memory(&self) {
        {
            let mut ep = self.epoch.lock().unwrap_or_else(|e| e.into_inner());
            *ep = ep.wrapping_add(1);
        }
        self.speculative_wanted
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clear();
        self.in_flight
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clear();
        self.cache.lock().unwrap_or_else(|e| e.into_inner()).clear();
    }

    #[allow(dead_code)]
    pub fn current_epoch(&self) -> u64 {
        *self.epoch.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn spawn_decode(
        &self,
        source: PageSource,
        quality: PageRenderQuality,
        key: String,
        speculative: bool,
    ) {
        let should_spawn = {
            let mut inflight = self.in_flight.lock().unwrap_or_else(|e| e.into_inner());
            inflight.insert(key.clone())
        };
        if !should_spawn {
            return;
        }
        let spawn_epoch = *self.epoch.lock().unwrap_or_else(|e| e.into_inner());
        let job = move || {
            let prefetcher = ImagePrefetcher::shared();
            let current_epoch = *prefetcher.epoch.lock().unwrap_or_else(|e| e.into_inner());
            if current_epoch != spawn_epoch {
                prefetcher
                    .in_flight
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .remove(&key);
                return;
            }
            if speculative {
                let wanted = prefetcher
                    .speculative_wanted
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .contains(&key);
                if !wanted {
                    prefetcher
                        .cache
                        .lock()
                        .unwrap_or_else(|e| e.into_inner())
                        .remove(&key);
                    prefetcher
                        .in_flight
                        .lock()
                        .unwrap_or_else(|e| e.into_inner())
                        .remove(&key);
                    return;
                }
            }

            let decoded = PageImageLoader::decode_rgba(&source, quality);

            let current_epoch_after = *prefetcher.epoch.lock().unwrap_or_else(|e| e.into_inner());
            if current_epoch_after == spawn_epoch {
                let mut map = prefetcher.cache.lock().unwrap_or_else(|e| e.into_inner());
                if let Some(entry) = map.get_mut(&key) {
                    match decoded {
                        Ok((w, h, rgba)) => {
                            let cost = rgba.len();
                            entry.state = PageImageState::Ready([w, h]);
                            entry.cost_bytes = cost;
                            let cache_guard = prefetcher
                                .image_cache
                                .lock()
                                .unwrap_or_else(|e| e.into_inner());
                            if let Some(cache) = cache_guard.as_ref() {
                                cache.rgba_into(&entry.pixels, w, h, rgba);
                            } else {
                                entry.pixels.set(w, h, rgba);
                            }
                        }
                        Err(msg) => {
                            entry.state = PageImageState::Failed(msg);
                        }
                    }
                }
            }

            prefetcher
                .in_flight
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .remove(&key);
            if current_epoch_after == spawn_epoch
                && let Some(waker) = prefetcher
                    .waker
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .as_ref()
            {
                waker();
            }
        };
        if speculative {
            self.pool.spawn(job);
        } else {
            self.pool.spawn_front(job);
        }
    }

    fn evict_lru(map: &mut HashMap<String, CachedPage>) {
        let mut items: Vec<(String, u64, usize)> = map
            .iter()
            .map(|(k, v)| (k.clone(), v.last_used, v.cost_bytes))
            .collect();
        items.sort_by_key(|item| item.1);
        let mut total: usize = items.iter().map(|i| i.2).sum();
        let target_count = (Self::MAX_COUNT * 3) / 4;
        let target_bytes = (Self::MAX_BYTES * 3) / 4;
        for (k, _, cost) in items {
            if map.len() <= target_count && total <= target_bytes {
                break;
            }
            if let Some(removed) = map.remove(&k) {
                total = total.saturating_sub(cost);
                drop(removed);
            }
        }
    }
}
