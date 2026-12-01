use crate::core::image_pipeline::{ImagePrefetcher, ThumbnailProvider};
use crate::core::localization::{LocKey, tf1};
use crate::core::ordering::{
    LibraryMoveDirection, LibraryOrdering, LibraryPagination, LibrarySelection,
};
use crate::core::persistence::{AppPreferences, LibraryState, StatePersistence, StoredCollection};
use crate::core::scanner::{LibraryScanError, LibraryScanner, ScanGeneration};
use crate::core::watcher::ProjectWatcher;
use crate::models::{
    ChapterItem, ChapterProgress, LibraryFilter, LibrarySort, LibrarySortOrder, MangaCollection,
    MangaItem, MangaProgress, ProjectSnapshot, ReadingStatus,
};
use crate::state::reading_session::ReadingSession;
use rune::{FileDialogOptions, TextEdit, Tx, Waker};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, mpsc};
use std::time::{Duration, Instant};
use uuid::Uuid;

pub struct ScanResultMessage {
    pub collection_id: Uuid,
    pub generation: u64,
    pub result: Result<ProjectSnapshot, LibraryScanError>,
}

pub struct AppState {
    pub collections: Vec<MangaCollection>,
    pub selected_collection_id: Option<Uuid>,
    pub progress_by_collection: HashMap<String, HashMap<String, MangaProgress>>,

    pub filter: LibraryFilter,
    pub search_edit: TextEdit,
    pub library_page: usize,
    pub page_size: usize,
    pub sidebar_collapsed: bool,

    pub selected_manga_id: Option<String>,
    pub library_columns: usize,
    pub is_library_search_focused: bool,

    pub prefs: AppPreferences,
    pub reading: Option<ReadingSession>,

    pub scanning_collection_ids: HashSet<Uuid>,
    pub scanned_collection_ids: HashSet<Uuid>,
    pub error_message: Option<String>,

    // UI transient state (menus, dialogs, welcome explainer)
    pub show_structure: bool,
    pub about_open: bool,
    pub sort_menu_open: bool,
    pub actions_menu_open: bool,
    pub fit_menu_open: bool,
    pub collection_context_menu: Option<(Uuid, [f32; 2])>,
    pub card_context_menu: Option<(String, [f32; 2])>,
    pub card_submenu_chapters_open: bool,
    pub card_submenu_group_open: Option<usize>,
    pub hovered_manga_id: Option<String>,
    pub hovered_continue_banner: bool,
    pub fallback_edit: TextEdit,
    pub reader_context_menu: Option<[f32; 2]>,
    pub window_size: [f32; 2],
    pub library_scroll: rune::Live<[f32; 2]>,

    // Concurrency & background services
    pub waker: Option<Waker>,
    scan_generation: Arc<ScanGeneration>,
    scan_tx: mpsc::Sender<ScanResultMessage>,
    scan_rx: mpsc::Receiver<ScanResultMessage>,
    watchers: HashMap<Uuid, (PathBuf, ProjectWatcher)>,
    watcher_events: Arc<Mutex<HashMap<Uuid, Instant>>>,
    pending_rescan_ids: HashSet<Uuid>,
    save_deadline: Option<Instant>,
    pub persistence_enabled: bool,
    pub is_demo_scene: bool,
    pending_auto_reader: bool,
    did_bootstrap: bool,
}

impl Default for AppState {
    fn default() -> Self {
        Self::new()
    }
}

impl AppState {
    const SAVE_DELAY: Duration = Duration::from_millis(450);
    const RESCAN_DEBOUNCE: Duration = Duration::from_millis(1200);

    pub fn new() -> Self {
        let (scan_tx, scan_rx) = mpsc::channel();
        let prefs = AppPreferences::load();
        Self {
            collections: Vec::new(),
            selected_collection_id: None,
            progress_by_collection: HashMap::new(),
            filter: LibraryFilter::All,
            search_edit: TextEdit::new(""),
            library_page: 0,
            page_size: LibraryPagination::DEFAULT_PAGE_SIZE,
            sidebar_collapsed: false,
            selected_manga_id: None,
            library_columns: 4,
            is_library_search_focused: false,
            prefs,
            reading: None,
            scanning_collection_ids: HashSet::new(),
            scanned_collection_ids: HashSet::new(),
            error_message: None,
            show_structure: false,
            about_open: false,
            sort_menu_open: false,
            actions_menu_open: false,
            fit_menu_open: false,
            collection_context_menu: None,
            card_context_menu: None,
            card_submenu_chapters_open: false,
            card_submenu_group_open: None,
            hovered_manga_id: None,
            hovered_continue_banner: false,
            fallback_edit: TextEdit::new(""),
            reader_context_menu: None,
            window_size: [1280.0, 820.0],
            library_scroll: rune::Live::new([0.0, 0.0]),
            waker: None,
            scan_generation: Arc::new(ScanGeneration::new()),
            scan_tx,
            scan_rx,
            watchers: HashMap::new(),
            watcher_events: Arc::new(Mutex::new(HashMap::new())),
            pending_rescan_ids: HashSet::new(),
            save_deadline: None,
            persistence_enabled: true,
            is_demo_scene: false,
            pending_auto_reader: false,
            did_bootstrap: false,
        }
    }

    pub fn setup(&mut self, waker: Waker, extra_args: &[String]) {
        self.waker = Some(waker.clone());
        ThumbnailProvider::shared().set_waker(waker.clone());
        ImagePrefetcher::shared().set_waker(waker);

        std::thread::spawn(|| {
            crate::core::archive::ArchiveStore::prune_cache_if_needed();
        });

        if !self.is_demo_scene {
            self.bootstrap(extra_args);
        }
    }

    pub fn bootstrap(&mut self, args: &[String]) {
        if self.did_bootstrap {
            return;
        }
        self.did_bootstrap = true;
        self.pending_auto_reader = args.iter().any(|a| a == "--open-reader");

        if self.persistence_enabled
            && let Some(state) = StatePersistence::load()
        {
            self.progress_by_collection = state.progress;
            self.selected_collection_id = state.selected_collection_id;
            for record in state.collections {
                let path = PathBuf::from(&record.path);
                let available = path.is_dir();
                let name = if record.name.is_empty() {
                    path.file_name()
                        .map(|s| s.to_string_lossy().into_owned())
                        .unwrap_or_default()
                } else {
                    record.name
                };
                self.collections.push(MangaCollection {
                    id: record.id,
                    name,
                    directory_path: path,
                    mangas: Vec::new(),
                    is_available: available,
                    last_manga_id: record.last_manga_id,
                    bookmark: record.bookmark,
                });
            }
        }

        match Self::parse_project_arg(args) {
            ProjectArg::Absent => {}
            ProjectArg::MissingValue => {
                self.error_message =
                    Some(crate::core::localization::t(LocKey::MissingProjectPath).to_owned());
            }
            ProjectArg::Path(raw) => {
                let path = std::fs::canonicalize(&raw).unwrap_or_else(|_| PathBuf::from(&raw));
                if path.is_dir() {
                    if let Some(existing) = self
                        .collections
                        .iter()
                        .find(|c| Self::canonical_path(&c.directory_path) == path)
                    {
                        self.selected_collection_id = Some(existing.id);
                    } else {
                        let id = Uuid::new_v4();
                        let name = path
                            .file_name()
                            .map(|s| s.to_string_lossy().into_owned())
                            .unwrap_or_default();
                        self.collections.push(MangaCollection {
                            id,
                            name,
                            directory_path: path,
                            mangas: Vec::new(),
                            is_available: true,
                            last_manga_id: None,
                            bookmark: None,
                        });
                        self.selected_collection_id = Some(id);
                    }
                } else {
                    self.error_message = Some(tf1(LocKey::CollectionUnavailable, path.display()));
                }
            }
        }

        if !self
            .selected_collection_id
            .is_some_and(|id| self.collections.iter().any(|c| c.id == id))
        {
            self.selected_collection_id = self.collections.first().map(|c| c.id);
        }

        if self.collections.is_empty() {
            self.pending_auto_reader = false;
            return;
        }

        self.save_now();
        self.start_initial_scans();
    }

    fn parse_project_arg(args: &[String]) -> ProjectArg {
        let Some(idx) = args.iter().position(|a| a == "--project") else {
            return ProjectArg::Absent;
        };
        let Some(val) = args.get(idx + 1) else {
            return ProjectArg::MissingValue;
        };
        if val.starts_with("--") {
            ProjectArg::MissingValue
        } else {
            ProjectArg::Path(val.clone())
        }
    }

    fn start_initial_scans(&mut self) {
        let mut ordered: Vec<Uuid> = self
            .collections
            .iter()
            .filter(|c| c.is_available)
            .map(|c| c.id)
            .collect();
        if ordered.is_empty() {
            self.pending_auto_reader = false;
            self.save_now();
            return;
        }
        if let Some(sel) = self.selected_collection_id
            && let Some(pos) = ordered.iter().position(|&id| id == sel)
        {
            ordered.remove(pos);
            ordered.insert(0, sel);
        }
        for id in ordered {
            self.scan(id);
        }
    }

    // MARK: - Poll

    pub fn poll(&mut self, clock: f64, tx: &mut Tx) -> bool {
        let mut changed = false;
        let now = Instant::now();

        // 1. Drain completed scans
        while let Ok(msg) = self.scan_rx.try_recv() {
            if !self
                .scan_generation
                .is_current(msg.collection_id, msg.generation)
            {
                continue;
            }
            self.scanning_collection_ids.remove(&msg.collection_id);
            self.scanned_collection_ids.insert(msg.collection_id);
            match msg.result {
                Ok(snapshot) => {
                    self.apply_snapshot(snapshot, msg.collection_id);
                    if self.pending_auto_reader
                        && Some(msg.collection_id) == self.selected_collection_id
                    {
                        self.pending_auto_reader = false;
                        if let Some((manga, chapter, page)) = self.auto_open_target() {
                            self.open_reader(manga, Some(chapter), Some(page), false);
                        }
                    }
                    self.save_now();
                }
                Err(err) => {
                    self.mark_scan_failed(msg.collection_id, err);
                }
            }
            if self.pending_rescan_ids.remove(&msg.collection_id) {
                self.scan(msg.collection_id);
            }
            changed = true;
        }

        // 2. Check debounced FSEvents watcher rescans
        let mut ready_rescans = Vec::new();
        let mut next_rescan_wake: Option<Duration> = None;
        if let Ok(mut events) = self.watcher_events.lock() {
            let mut expired = Vec::new();
            for (&id, &when) in events.iter() {
                let due = when + Self::RESCAN_DEBOUNCE;
                if now >= due {
                    expired.push(id);
                } else {
                    let rem = due.saturating_duration_since(now);
                    next_rescan_wake = Some(match next_rescan_wake {
                        Some(cur) => cur.min(rem),
                        None => rem,
                    });
                }
            }
            for id in expired {
                events.remove(&id);
                ready_rescans.push(id);
            }
        }
        if let Some(dur) = next_rescan_wake {
            tx.wake_after(dur);
        }
        for id in ready_rescans {
            if self.scanning_collection_ids.contains(&id) {
                self.pending_rescan_ids.insert(id);
            } else {
                self.scan(id);
                changed = true;
            }
        }

        // 3. Poll active reading session
        if let Some(mut session) = self.reading.take() {
            if session.poll(clock, now, tx) {
                changed = true;
            }
            if let Some((manga, chapter, page, completed)) = session.progress_record_needed() {
                self.record_progress(&manga, &chapter, page, completed, tx);
            }
            self.reading = Some(session);
        }

        // 4. Debounced state save
        if let Some(deadline) = self.save_deadline
            && now >= deadline
        {
            self.save_deadline = None;
            self.save_now();
        }

        changed
    }

    // MARK: - Active collection accessors

    pub fn selected_collection(&self) -> Option<&MangaCollection> {
        let id = self.selected_collection_id?;
        self.collections.iter().find(|c| c.id == id)
    }

    pub fn active_collection_key(&self) -> String {
        self.selected_collection_id
            .map(|id| id.to_string())
            .unwrap_or_default()
    }

    pub fn mangas(&self) -> &[MangaItem] {
        self.selected_collection()
            .map(|c| c.mangas.as_slice())
            .unwrap_or(&[])
    }

    pub fn project_path(&self) -> Option<&Path> {
        self.selected_collection()
            .map(|c| c.directory_path.as_path())
    }

    pub fn project_name(&self) -> String {
        let raw = self
            .selected_collection()
            .map(|c| c.name.trim())
            .unwrap_or("");
        if raw.is_empty() {
            crate::core::localization::t(LocKey::DefaultCollectionName).to_owned()
        } else {
            raw.to_owned()
        }
    }

    pub fn last_manga_id(&self) -> Option<&str> {
        self.selected_collection()
            .and_then(|c| c.last_manga_id.as_deref())
    }

    pub fn set_last_manga_id(&mut self, id: Option<String>) {
        if let Some(sel) = self.selected_collection_id
            && let Some(col) = self.collections.iter_mut().find(|c| c.id == sel)
        {
            col.last_manga_id = id;
        }
    }

    pub fn progress_map(&self) -> Option<&HashMap<String, MangaProgress>> {
        let key = self.active_collection_key();
        self.progress_by_collection.get(&key)
    }

    #[allow(dead_code)]
    pub fn is_scanning(&self) -> bool {
        !self.scanning_collection_ids.is_empty()
    }

    pub fn is_scanning_selected(&self) -> bool {
        self.selected_collection_id
            .is_some_and(|id| self.scanning_collection_ids.contains(&id))
    }

    pub fn is_loading_selected_collection(&self) -> bool {
        let Some(id) = self.selected_collection_id else {
            return false;
        };
        self.is_scanning_selected()
            && self.mangas().is_empty()
            && !self.scanned_collection_ids.contains(&id)
    }

    // MARK: - Collections CRUD

    pub fn prompt_add_collection(&self, tx: &mut Tx) {
        let mut opts = FileDialogOptions {
            title: crate::core::localization::t(LocKey::AddCollectionsTitle).to_owned(),
            ..Default::default()
        };
        if let Some(p) = self.project_path().and_then(|p| p.parent()) {
            opts.directory = Some(p.to_path_buf());
        }
        tx.open_folder(opts, |s: &mut AppState, result, _| match result {
            Ok(Some(path)) => s.add_collections(&[path]),
            Ok(None) => {}
            Err(e) => s.error_message = Some(e.0),
        });
    }

    pub fn add_collections(&mut self, paths: &[PathBuf]) {
        let mut added = Vec::new();
        for raw in paths {
            let path = Self::canonical_path(raw);
            if !path.is_dir() {
                continue;
            }
            if self
                .collections
                .iter()
                .any(|c| Self::canonical_path(&c.directory_path) == path)
            {
                continue;
            }
            let id = Uuid::new_v4();
            let name = path
                .file_name()
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_default();
            self.collections.push(MangaCollection {
                id,
                name,
                directory_path: path,
                mangas: Vec::new(),
                is_available: true,
                last_manga_id: None,
                bookmark: None,
            });
            added.push(id);
        }

        if added.is_empty() {
            if !paths.is_empty() {
                self.error_message =
                    Some(crate::core::localization::t(LocKey::AlreadyAdded).to_owned());
            }
            return;
        }

        if self.reading.is_none() {
            self.selected_collection_id = Some(added[0]);
            self.search_edit.clear();
            self.filter = LibraryFilter::All;
            self.library_page = 0;
        }

        for id in added {
            self.scan(id);
        }
        self.save_now();
    }

    pub fn select_collection(&mut self, id: Uuid) {
        if self.reading.is_some() {
            return;
        }
        if !self.collections.iter().any(|c| c.id == id) {
            return;
        }
        if self.selected_collection_id == Some(id) {
            return;
        }
        self.selected_collection_id = Some(id);
        self.search_edit.clear();
        self.filter = LibraryFilter::All;
        self.library_page = 0;
        self.library_scroll.snap([0.0, 0.0]);
        self.selected_manga_id = None;
        self.close_menus();
        self.save_now();
    }

    pub fn remove_selected_collection(&mut self) {
        if let Some(id) = self.selected_collection_id {
            self.remove_collection(id);
        }
    }

    pub fn remove_collection(&mut self, id: Uuid) {
        if self.reading.is_some() {
            return;
        }
        self.scan_generation.invalidate(id);
        self.pending_rescan_ids.remove(&id);
        self.scanning_collection_ids.remove(&id);
        self.scanned_collection_ids.remove(&id);
        self.watchers.remove(&id);
        if let Ok(mut events) = self.watcher_events.lock() {
            events.remove(&id);
        }
        self.collections.retain(|c| c.id != id);
        self.progress_by_collection.remove(&id.to_string());

        if self.selected_collection_id == Some(id) {
            self.selected_collection_id = self.collections.first().map(|c| c.id);
            self.search_edit.clear();
            self.filter = LibraryFilter::All;
            self.library_page = 0;
            self.selected_manga_id = None;
        }
        self.close_menus();
        self.save_now();
    }

    pub fn refresh(&mut self) {
        if let Some(id) = self.selected_collection_id {
            self.scan(id);
        }
    }

    pub fn reveal_path(&mut self, path: &Path, tx: &mut Tx) {
        if let Err(e) = tx.reveal_path(path) {
            self.error_message = Some(e.to_string());
        }
    }

    // MARK: - Scanning & Watching

    pub fn scan(&mut self, collection_id: Uuid) {
        let Some(col) = self.collections.iter().find(|c| c.id == collection_id) else {
            return;
        };
        let path = col.directory_path.clone();
        self.pending_rescan_ids.remove(&collection_id);
        let generation = self.scan_generation.begin(collection_id);
        self.scanning_collection_ids.insert(collection_id);

        let tx = self.scan_tx.clone();
        let waker = self.waker.clone();
        std::thread::Builder::new()
            .name("komafold-scan".into())
            .spawn(move || {
                let result = LibraryScanner::scan(&path);
                let _ = tx.send(ScanResultMessage {
                    collection_id,
                    generation,
                    result,
                });
                if let Some(w) = waker {
                    w();
                }
            })
            .ok();
    }

    fn apply_snapshot(&mut self, snapshot: ProjectSnapshot, id: Uuid) {
        let Some(idx) = self.collections.iter().position(|c| c.id == id) else {
            return;
        };
        let content_changed = self.collections[idx].mangas.len() != snapshot.mangas.len()
            || !self.collections[idx]
                .mangas
                .iter()
                .zip(snapshot.mangas.iter())
                .all(|(a, b)| a.has_same_content(b));

        if content_changed {
            self.collections[idx].mangas = snapshot.mangas.clone();
        }
        self.collections[idx].is_available = true;
        if self.collections[idx].name.is_empty() && !snapshot.name.is_empty() {
            self.collections[idx].name = snapshot.name;
        }

        if content_changed {
            if let Some(last) = &self.collections[idx].last_manga_id
                && !self.collections[idx].mangas.iter().any(|m| &m.id == last)
            {
                self.collections[idx].last_manga_id =
                    self.collections[idx].mangas.first().map(|m| m.id.clone());
            }
            if Some(id) == self.selected_collection_id
                && let Some(sel) = &self.selected_manga_id
                && !self.collections[idx].mangas.iter().any(|m| &m.id == sel)
            {
                self.selected_manga_id = None;
            }
        }

        self.start_watcher_if_needed(id);

        if Some(id) == self.selected_collection_id
            && let Some(session) = &self.reading
        {
            let still_exists = self.collections[idx].mangas.iter().any(|m| {
                m.id == session.manga.id && m.chapters.iter().any(|c| c.id == session.chapter.id)
            });
            if !still_exists {
                self.close_reader();
            }
        }

        if Some(id) == self.selected_collection_id && content_changed {
            self.clamp_page();
        }
    }

    fn mark_scan_failed(&mut self, id: Uuid, err: LibraryScanError) {
        if let Some(col) = self.collections.iter_mut().find(|c| c.id == id) {
            col.is_available = false;
        }
        self.watchers.remove(&id);
        self.error_message = Some(err.to_string());
    }

    fn start_watcher_if_needed(&mut self, id: Uuid) {
        let Some(col) = self.collections.iter().find(|c| c.id == id) else {
            return;
        };
        if !col.is_available {
            self.watchers.remove(&id);
            return;
        }
        let canon = Self::canonical_path(&col.directory_path);
        if let Some((existing_path, _)) = self.watchers.get(&id)
            && *existing_path == canon
        {
            return;
        }
        self.watchers.remove(&id);

        let events = Arc::clone(&self.watcher_events);
        let waker = self.waker.clone();
        if let Some(watcher) = ProjectWatcher::start(&col.directory_path, move || {
            if let Ok(mut guard) = events.lock() {
                guard.insert(id, Instant::now());
            }
            if let Some(w) = &waker {
                w();
            }
        }) {
            self.watchers.insert(id, (canon, watcher));
        }
    }

    fn canonical_path(path: &Path) -> PathBuf {
        std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf())
    }

    // MARK: - Filtering / Sorting / Pagination

    pub fn set_filter(&mut self, filter: LibraryFilter) {
        if self.filter != filter {
            self.filter = filter;
            self.library_page = 0;
            self.library_scroll.snap([0.0, 0.0]);
            self.selected_manga_id = None;
        }
    }

    pub fn select_sort(&mut self, sort: LibrarySort) {
        if self.prefs.sort == sort {
            self.prefs.sort_order = self.prefs.sort_order.toggled();
        } else {
            self.prefs.sort = sort;
            self.prefs.sort_order = sort.default_order();
        }
        self.prefs.save();
        self.library_page = 0;
        self.library_scroll.snap([0.0, 0.0]);
        self.selected_manga_id = None;
    }

    pub fn set_sort_order(&mut self, order: LibrarySortOrder) {
        if self.prefs.sort_order != order {
            self.prefs.sort_order = order;
            self.prefs.save();
            self.library_page = 0;
            self.selected_manga_id = None;
        }
    }

    pub fn clear_filters(&mut self) {
        self.search_edit.clear();
        self.filter = LibraryFilter::All;
        self.library_page = 0;
    }

    pub fn filtered_mangas(&self) -> Vec<MangaItem> {
        let query = self.search_edit.text.as_str().trim().to_lowercase();
        let empty_progress = HashMap::new();
        let progress = self.progress_map().unwrap_or(&empty_progress);

        let matches: Vec<MangaItem> = self
            .mangas()
            .iter()
            .filter(|manga| {
                if !query.is_empty() {
                    let match_title = manga.title.to_lowercase().contains(&query);
                    let match_chapter = manga
                        .chapters
                        .iter()
                        .any(|c| c.title.to_lowercase().contains(&query));
                    if !match_title && !match_chapter {
                        return false;
                    }
                }
                match self.filter {
                    LibraryFilter::All => true,
                    LibraryFilter::Reading => self.status_for(manga) == ReadingStatus::Reading,
                    LibraryFilter::Completed => self.status_for(manga) == ReadingStatus::Completed,
                }
            })
            .cloned()
            .collect();

        LibraryOrdering::sorted(
            &matches,
            self.prefs.sort,
            Some(self.prefs.sort_order),
            progress,
        )
    }

    pub fn sorted_mangas(&self) -> Vec<MangaItem> {
        let empty_progress = HashMap::new();
        let progress = self.progress_map().unwrap_or(&empty_progress);
        LibraryOrdering::sorted(
            self.mangas(),
            self.prefs.sort,
            Some(self.prefs.sort_order),
            progress,
        )
    }

    fn reading_navigation_mangas(&self, current_manga_id: &str) -> Vec<MangaItem> {
        let filtered = self.filtered_mangas();
        if filtered.iter().any(|m| m.id == current_manga_id) {
            filtered
        } else {
            self.sorted_mangas()
        }
    }

    fn select_manga_and_sync_page(&mut self, manga_id: &str) {
        let items = self.filtered_mangas();
        if let Some(idx) = items.iter().position(|m| m.id == manga_id) {
            let new_page = idx / self.page_size.max(1);
            if self.library_page != new_page {
                self.library_page = new_page;
                self.library_scroll.snap([0.0, 0.0]);
            }
        }
        self.selected_manga_id = Some(manga_id.to_string());
    }

    pub fn filter_count(&self, filter: LibraryFilter) -> usize {
        match filter {
            LibraryFilter::All => self.mangas().len(),
            LibraryFilter::Reading => self
                .mangas()
                .iter()
                .filter(|m| self.status_for(m) == ReadingStatus::Reading)
                .count(),
            LibraryFilter::Completed => self
                .mangas()
                .iter()
                .filter(|m| self.status_for(m) == ReadingStatus::Completed)
                .count(),
        }
    }

    pub fn page_count(&self) -> usize {
        LibraryPagination::page_count(self.filtered_mangas().len(), self.page_size)
    }

    pub fn current_page(&self) -> usize {
        LibraryPagination::clamped_page(
            self.library_page,
            self.filtered_mangas().len(),
            self.page_size,
        )
    }

    pub fn page_mangas(&self) -> Vec<MangaItem> {
        let all = self.filtered_mangas();
        let range = LibraryPagination::range(all.len(), self.library_page, self.page_size);
        all.get(range).unwrap_or(&[]).to_vec()
    }

    pub fn page_range_text(&self) -> String {
        LibraryPagination::range_label(
            self.filtered_mangas().len(),
            self.library_page,
            self.page_size,
            crate::core::localization::Localization::current(),
        )
    }

    pub fn next_page(&mut self) {
        if self.current_page() + 1 < self.page_count() {
            self.library_page = self.current_page() + 1;
            self.library_scroll.snap([0.0, 0.0]);
            self.selected_manga_id = None;
        }
    }

    pub fn previous_page(&mut self) {
        if self.current_page() > 0 {
            self.library_page = self.current_page() - 1;
            self.library_scroll.snap([0.0, 0.0]);
            self.selected_manga_id = None;
        }
    }

    pub fn clamp_page(&mut self) {
        let clamped = self.current_page();
        if self.library_page != clamped {
            self.library_page = clamped;
        }
    }

    // MARK: - Library keyboard navigation

    pub fn focus_library_search(&mut self, tx: &mut Tx) {
        if self.sidebar_collapsed {
            self.sidebar_collapsed = false;
        }
        tx.focus("sidebar-search-input", true);
    }

    pub fn move_library_selection(&mut self, direction: LibraryMoveDirection) {
        let items = self.filtered_mangas();
        let Some(id) = LibrarySelection::move_selection(
            self.selected_manga_id.as_deref(),
            direction,
            &items,
            self.library_columns,
        ) else {
            return;
        };
        self.select_manga_and_sync_page(&id);
    }

    pub fn open_selected_manga(&mut self) {
        let items = self.filtered_mangas();
        let chosen = self
            .selected_manga_id
            .as_deref()
            .and_then(|id| items.iter().find(|m| m.id == id))
            .or_else(|| items.first())
            .cloned();
        if let Some(manga) = chosen {
            self.selected_manga_id = Some(manga.id.clone());
            self.open_reader(manga, None, None, false);
        }
    }

    // MARK: - Progress

    pub fn status_for(&self, manga: &MangaItem) -> ReadingStatus {
        let Some(mp) = self.progress_map().and_then(|m| m.get(&manga.id)) else {
            return ReadingStatus::Unread;
        };
        if manga.chapters.is_empty() {
            return ReadingStatus::Unread;
        }
        let has_started = manga
            .chapters
            .iter()
            .any(|c| mp.chapters.contains_key(&c.id));
        if !has_started {
            return ReadingStatus::Unread;
        }
        let all_completed = manga
            .chapters
            .iter()
            .all(|c| mp.chapters.get(&c.id).is_some_and(|cp| cp.is_completed));
        if all_completed {
            ReadingStatus::Completed
        } else {
            ReadingStatus::Reading
        }
    }

    pub fn progress_fraction(&self, manga: &MangaItem) -> f64 {
        let empty = HashMap::new();
        let progress = self.progress_map().unwrap_or(&empty);
        LibraryOrdering::progress_fraction(manga, progress)
    }

    pub fn resume_chapter<'a>(&self, manga: &'a MangaItem) -> Option<&'a ChapterItem> {
        if manga.chapters.is_empty() {
            return None;
        }
        if let Some(last_id) = self
            .progress_map()
            .and_then(|m| m.get(&manga.id))
            .and_then(|mp| mp.last_chapter_id.as_deref())
            && let Some(ch) = manga.chapters.iter().find(|c| c.id == last_id)
        {
            return Some(ch);
        }
        manga.chapters.first()
    }

    pub fn resume_page(&self, manga: &MangaItem, chapter: &ChapterItem) -> usize {
        let saved = self
            .progress_map()
            .and_then(|m| m.get(&manga.id))
            .and_then(|mp| mp.chapters.get(&chapter.id))
            .map(|cp| cp.page_index)
            .unwrap_or(0);
        saved.min(chapter.page_count().saturating_sub(1))
    }

    pub fn record_progress(
        &mut self,
        manga: &MangaItem,
        chapter: &ChapterItem,
        page_index: usize,
        is_completed: bool,
        tx: &mut Tx,
    ) {
        let key = self.active_collection_key();
        if key.is_empty() {
            return;
        }
        let col_map = self.progress_by_collection.entry(key).or_default();
        let mp = col_map.entry(manga.id.clone()).or_default();
        let now = chrono::Utc::now();
        let cp = mp
            .chapters
            .entry(chapter.id.clone())
            .or_insert(ChapterProgress {
                page_index,
                is_completed: false,
                updated_at: now,
            });
        cp.page_index = page_index;
        cp.is_completed = cp.is_completed || is_completed;
        cp.updated_at = now;
        mp.last_chapter_id = Some(chapter.id.clone());
        mp.updated_at = now;

        self.set_last_manga_id(Some(manga.id.clone()));
        self.schedule_save(tx);
    }

    pub fn note_opened(&mut self, manga: &MangaItem, chapter: &ChapterItem, tx: Option<&mut Tx>) {
        let key = self.active_collection_key();
        if key.is_empty() {
            return;
        }
        let col_map = self.progress_by_collection.entry(key).or_default();
        let mp = col_map.entry(manga.id.clone()).or_default();
        mp.last_chapter_id = Some(chapter.id.clone());
        mp.updated_at = chrono::Utc::now();
        self.set_last_manga_id(Some(manga.id.clone()));
        if let Some(tx) = tx {
            self.schedule_save(tx);
        } else {
            self.save_now();
        }
    }

    pub fn set_manga_read(&mut self, manga: &MangaItem, read: bool, tx: &mut Tx) {
        let key = self.active_collection_key();
        if key.is_empty() {
            return;
        }
        let col_map = self.progress_by_collection.entry(key).or_default();
        if read {
            let mp = col_map.entry(manga.id.clone()).or_default();
            let now = chrono::Utc::now();
            for ch in &manga.chapters {
                mp.chapters.insert(
                    ch.id.clone(),
                    ChapterProgress {
                        page_index: ch.page_count().saturating_sub(1),
                        is_completed: true,
                        updated_at: now,
                    },
                );
            }
            mp.last_chapter_id = manga.chapters.last().map(|c| c.id.clone());
            mp.updated_at = now;
        } else {
            col_map.remove(&manga.id);
        }
        self.schedule_save(tx);
    }

    pub fn schedule_save(&mut self, tx: &mut Tx) {
        self.save_deadline = Some(Instant::now() + Self::SAVE_DELAY);
        tx.wake_after(Self::SAVE_DELAY);
    }

    pub fn save_now(&mut self) {
        self.save_deadline = None;
        if !self.persistence_enabled {
            return;
        }
        StatePersistence::save_queued(self.make_state());
    }

    pub fn shutdown(&mut self) {
        if let Some(session) = self.reading.take() {
            if let Some((manga, chapter, page, completed)) = session.current_progress_snapshot() {
                let key = self.active_collection_key();
                if !key.is_empty() {
                    let col_map = self.progress_by_collection.entry(key).or_default();
                    let mp = col_map.entry(manga.id.clone()).or_default();
                    let now = chrono::Utc::now();
                    let cp = mp
                        .chapters
                        .entry(chapter.id.clone())
                        .or_insert(ChapterProgress {
                            page_index: page,
                            is_completed: false,
                            updated_at: now,
                        });
                    cp.page_index = page;
                    cp.is_completed = cp.is_completed || completed;
                    cp.updated_at = now;
                    mp.last_chapter_id = Some(chapter.id.clone());
                    mp.updated_at = now;
                }
            }
        }
        self.watchers.clear();
        if self.persistence_enabled {
            StatePersistence::save_synchronously(&self.make_state());
        }
    }

    fn make_state(&self) -> LibraryState {
        let collections = self
            .collections
            .iter()
            .map(|c| StoredCollection {
                id: c.id,
                name: c.name.clone(),
                path: Self::canonical_path(&c.directory_path)
                    .to_string_lossy()
                    .into_owned(),
                bookmark: c.bookmark.clone(),
                last_manga_id: c.last_manga_id.clone(),
            })
            .collect();
        LibraryState {
            version: 2,
            collections,
            selected_collection_id: self.selected_collection_id,
            progress: self.progress_by_collection.clone(),
            updated_at: chrono::Utc::now(),
        }
    }

    // MARK: - Reader lifecycle

    pub fn auto_open_target(&self) -> Option<(MangaItem, ChapterItem, usize)> {
        self.resume_target(false, false)
    }

    pub fn continue_target(&self) -> Option<(MangaItem, ChapterItem, usize)> {
        self.resume_target(true, true)
    }

    fn resume_target(
        &self,
        require_progress: bool,
        skip_completed: bool,
    ) -> Option<(MangaItem, ChapterItem, usize)> {
        let mangas = self.mangas();
        if mangas.is_empty() {
            return None;
        }
        let progress = self.progress_map();
        let candidates: Vec<&MangaItem> = mangas
            .iter()
            .filter(|m| {
                let has_prog = progress.is_some_and(|p| p.contains_key(&m.id));
                if !has_prog {
                    return false;
                }
                if skip_completed && self.status_for(m) != ReadingStatus::Reading {
                    return false;
                }
                true
            })
            .collect();

        let most_recent = candidates.iter().copied().max_by_key(|m| {
            progress
                .and_then(|p| p.get(&m.id))
                .map(|mp| mp.updated_at)
                .unwrap_or(chrono::DateTime::<chrono::Utc>::MIN_UTC)
        });

        let preferred = self
            .last_manga_id()
            .and_then(|id| candidates.iter().copied().find(|m| m.id == id));

        let chosen = preferred.or(most_recent).or_else(|| {
            if require_progress {
                None
            } else {
                mangas.first()
            }
        })?;

        if require_progress && !progress.is_some_and(|p| p.contains_key(&chosen.id)) {
            return None;
        }
        let chapter = self.resume_chapter(chosen)?.clone();
        let page = self.resume_page(chosen, &chapter);
        Some((chosen.clone(), chapter, page))
    }

    pub fn open_reader(
        &mut self,
        manga: MangaItem,
        chapter: Option<ChapterItem>,
        start_page: Option<usize>,
        restart: bool,
    ) {
        if self.selected_collection_id.is_none() {
            return;
        }
        let selected_chapter = if let Some(ch) = chapter {
            Some(ch)
        } else if restart {
            manga.chapters.first().cloned()
        } else {
            self.resume_chapter(&manga).cloned()
        };
        let Some(ch) = selected_chapter else {
            return;
        };
        let page = if restart {
            0
        } else {
            start_page.unwrap_or_else(|| self.resume_page(&manga, &ch))
        };

        self.close_menus();
        self.select_manga_and_sync_page(&manga.id);
        self.is_library_search_focused = false;

        let mut session = ReadingSession::new(
            manga.clone(),
            ch.clone(),
            page,
            &self.prefs,
            self.waker.clone(),
        );
        session.viewport_size = self.window_size;
        self.reading = Some(session);
        self.note_opened(&manga, &ch, None);
    }

    pub fn restart_manga(&mut self, manga: MangaItem) {
        let key = self.active_collection_key();
        if !key.is_empty() {
            let col_map = self.progress_by_collection.entry(key).or_default();
            col_map.insert(manga.id.clone(), MangaProgress::default());
        }
        self.set_last_manga_id(Some(manga.id.clone()));
        self.open_reader(manga, None, Some(0), true);
    }

    pub fn close_reader(&mut self) {
        if let Some(session) = self.reading.take() {
            if let Some((manga, chapter, page, completed)) = session.current_progress_snapshot() {
                let key = self.active_collection_key();
                if !key.is_empty() {
                    let col_map = self.progress_by_collection.entry(key).or_default();
                    let mp = col_map.entry(manga.id.clone()).or_default();
                    let now = chrono::Utc::now();
                    let cp = mp
                        .chapters
                        .entry(chapter.id.clone())
                        .or_insert(ChapterProgress {
                            page_index: page,
                            is_completed: false,
                            updated_at: now,
                        });
                    cp.page_index = page;
                    cp.is_completed = cp.is_completed || completed;
                    cp.updated_at = now;
                    mp.last_chapter_id = Some(chapter.id.clone());
                    mp.updated_at = now;
                    self.set_last_manga_id(Some(manga.id));
                }
            }
            self.save_now();
        }
        self.reader_context_menu = None;
        self.fit_menu_open = false;
        ImagePrefetcher::shared().release_memory();
    }

    pub fn close_reader_tx(&mut self, tx: &mut Tx) {
        self.close_reader();
        let scroll = self.library_scroll.get();
        if scroll[1] > 0.5 || scroll[0] > 0.5 {
            tx.scroll_to_instant("library-viewport", scroll[0], scroll[1]);
        }
    }

    #[allow(dead_code)]
    pub fn continue_reading(&mut self) {
        if let Some((manga, chapter, page)) = self.continue_target() {
            self.open_reader(manga, Some(chapter), Some(page), false);
        }
    }

    // MARK: - Chapter ordering

    pub fn next_reading_target(
        &self,
        manga_id: &str,
        chapter_id: &str,
    ) -> Option<(MangaItem, ChapterItem)> {
        let mangas = self.reading_navigation_mangas(manga_id);
        let manga_idx = mangas.iter().position(|m| m.id == manga_id)?;
        let manga = &mangas[manga_idx];

        if let Some(ch_idx) = manga.chapters.iter().position(|c| c.id == chapter_id)
            && ch_idx + 1 < manga.chapters.len()
        {
            return Some((manga.clone(), manga.chapters[ch_idx + 1].clone()));
        }

        for next_manga in mangas.iter().skip(manga_idx + 1) {
            if let Some(ch) = next_manga.chapters.first() {
                return Some((next_manga.clone(), ch.clone()));
            }
        }
        None
    }

    pub fn previous_reading_target(
        &self,
        manga_id: &str,
        chapter_id: &str,
    ) -> Option<(MangaItem, ChapterItem)> {
        let mangas = self.reading_navigation_mangas(manga_id);
        let manga_idx = mangas.iter().position(|m| m.id == manga_id)?;
        let manga = &mangas[manga_idx];

        if let Some(ch_idx) = manga.chapters.iter().position(|c| c.id == chapter_id)
            && ch_idx > 0
        {
            return Some((manga.clone(), manga.chapters[ch_idx - 1].clone()));
        }

        for prev_manga in mangas[..manga_idx].iter().rev() {
            if let Some(ch) = prev_manga.chapters.last() {
                return Some((prev_manga.clone(), ch.clone()));
            }
        }
        None
    }

    pub fn can_step_in_reader(&self, forward: bool) -> bool {
        let Some(r) = self.reading.as_ref() else {
            return false;
        };
        if forward {
            if r.layout_mode == crate::models::LayoutMode::Webtoon {
                r.current_page_index + 1 < r.page_slots.len()
                    || self
                        .next_reading_target(&r.manga.id, &r.chapter.id)
                        .is_some()
            } else {
                r.spread_index + 1 < r.spreads.len()
                    || self
                        .next_reading_target(&r.manga.id, &r.chapter.id)
                        .is_some()
            }
        } else if r.layout_mode == crate::models::LayoutMode::Webtoon {
            r.current_page_index > 0
                || self
                    .previous_reading_target(&r.manga.id, &r.chapter.id)
                    .is_some()
        } else {
            r.spread_index > 0
                || self
                    .previous_reading_target(&r.manga.id, &r.chapter.id)
                    .is_some()
        }
    }

    pub fn reader_step(&mut self, forward: bool, tx: &mut Tx) {
        let outcome = {
            let Some(r) = &mut self.reading else {
                return;
            };
            if forward { r.next(tx) } else { r.previous(tx) }
        };
        match outcome {
            Some(true) => self.reader_step_next_chapter(tx),
            Some(false) => self.reader_step_previous_chapter(tx),
            None => {
                if self
                    .reading
                    .as_ref()
                    .is_some_and(|r| r.last_turn_forward.is_some())
                {
                    tx.animated();
                }
            }
        }
    }

    pub fn reader_screen_step(&mut self, forward: bool, tx: &mut Tx) {
        let handled = {
            let Some(r) = &mut self.reading else {
                return;
            };
            if r.scroll_screen(forward, tx) {
                true
            } else {
                r.layout_mode != crate::models::LayoutMode::Webtoon && r.zoom > 1.001
            }
        };
        if !handled {
            self.reader_step(forward, tx);
        }
    }

    fn reader_step_next_chapter(&mut self, tx: &mut Tx) {
        let Some(session) = self.reading.as_ref() else {
            return;
        };
        let target = self.next_reading_target(&session.manga.id, &session.chapter.id);
        let Some((next_manga, next_chapter)) = target else {
            if let Some(s) = &mut self.reading {
                s.show_toast(crate::core::localization::t(LocKey::ToastLastChapter), tx);
            }
            return;
        };
        self.switch_reader_chapter(next_manga, next_chapter, 0, tx);
    }

    fn reader_step_previous_chapter(&mut self, tx: &mut Tx) {
        let Some(session) = self.reading.as_ref() else {
            return;
        };
        let target = self.previous_reading_target(&session.manga.id, &session.chapter.id);
        let Some((prev_manga, prev_chapter)) = target else {
            if let Some(s) = &mut self.reading {
                s.show_toast(crate::core::localization::t(LocKey::ToastFirstChapter), tx);
            }
            return;
        };
        let start_page = prev_chapter.page_count().saturating_sub(1);
        self.switch_reader_chapter(prev_manga, prev_chapter, start_page, tx);
    }

    pub fn reader_next_chapter(&mut self, tx: &mut Tx) {
        let Some(session) = self.reading.as_ref() else {
            return;
        };
        let current_manga_id = session.manga.id.clone();
        let target = self.next_reading_target(&current_manga_id, &session.chapter.id);
        let Some((next_manga, next_chapter)) = target else {
            if let Some(s) = &mut self.reading {
                s.show_toast(crate::core::localization::t(LocKey::ToastLastChapter), tx);
            }
            return;
        };
        if next_manga.id != current_manga_id {
            let resume_ch = self
                .resume_chapter(&next_manga)
                .cloned()
                .unwrap_or(next_chapter);
            let resume_pg = self.resume_page(&next_manga, &resume_ch);
            self.switch_reader_chapter(next_manga, resume_ch, resume_pg, tx);
        } else {
            self.switch_reader_chapter(next_manga, next_chapter, 0, tx);
        }
    }

    pub fn reader_previous_chapter(&mut self, tx: &mut Tx) {
        let Some(session) = self.reading.as_ref() else {
            return;
        };
        let current_manga_id = session.manga.id.clone();
        let target = self.previous_reading_target(&current_manga_id, &session.chapter.id);
        let Some((prev_manga, prev_chapter)) = target else {
            if let Some(s) = &mut self.reading {
                s.show_toast(crate::core::localization::t(LocKey::ToastFirstChapter), tx);
            }
            return;
        };
        if prev_manga.id != current_manga_id {
            let resume_ch = self
                .resume_chapter(&prev_manga)
                .cloned()
                .unwrap_or(prev_chapter);
            let resume_pg = self.resume_page(&prev_manga, &resume_ch);
            self.switch_reader_chapter(prev_manga, resume_ch, resume_pg, tx);
        } else {
            let resume_pg = self.resume_page(&prev_manga, &prev_chapter);
            self.switch_reader_chapter(prev_manga, prev_chapter, resume_pg, tx);
        }
    }

    pub fn reader_open_chapter(&mut self, chapter: ChapterItem, tx: &mut Tx) {
        let Some(session) = self.reading.as_mut() else {
            return;
        };
        session.hide_chapter_picker();
        if chapter.id == session.chapter.id {
            return;
        }
        let manga = session.manga.clone();
        self.switch_reader_chapter(manga, chapter, 0, tx);
    }

    fn switch_reader_chapter(
        &mut self,
        new_manga: MangaItem,
        new_chapter: ChapterItem,
        start_page: usize,
        tx: &mut Tx,
    ) {
        if let Some(session) = &self.reading
            && let Some((m, c, p, done)) = session.current_progress_snapshot()
        {
            self.record_progress(&m, &c, p, done, tx);
        }
        let waker = self.waker.clone();
        self.select_manga_and_sync_page(&new_manga.id);
        if let Some(session) = &mut self.reading {
            session.switch_to(
                new_manga.clone(),
                new_chapter.clone(),
                start_page,
                waker,
                tx,
            );
        }
        self.note_opened(&new_manga, &new_chapter, Some(tx));
    }

    pub fn toggle_sidebar(&mut self) {
        self.sidebar_collapsed = !self.sidebar_collapsed;
    }

    pub fn close_menus(&mut self) {
        self.sort_menu_open = false;
        self.actions_menu_open = false;
        self.fit_menu_open = false;
        self.collection_context_menu = None;
        self.card_context_menu = None;
        self.card_submenu_chapters_open = false;
        self.card_submenu_group_open = None;
        self.reader_context_menu = None;
    }
}

enum ProjectArg {
    Absent,
    MissingValue,
    Path(String),
}
