use crate::models::{
    FitMode, LayoutMode, LibrarySort, LibrarySortOrder, MangaProgress, ReadingDirection,
};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock, mpsc};
use uuid::Uuid;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StoredCollection {
    pub id: Uuid,
    pub name: String,
    pub path: String,
    #[serde(default)]
    pub bookmark: Option<String>,
    #[serde(default, rename = "lastMangaID")]
    pub last_manga_id: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LibraryState {
    pub version: u32,
    pub collections: Vec<StoredCollection>,
    #[serde(default, rename = "selectedCollectionID")]
    pub selected_collection_id: Option<Uuid>,
    #[serde(default)]
    pub progress: HashMap<String, HashMap<String, MangaProgress>>,
    pub updated_at: chrono::DateTime<chrono::Utc>,
}

impl Default for LibraryState {
    fn default() -> Self {
        Self {
            version: 2,
            collections: Vec::new(),
            selected_collection_id: None,
            progress: HashMap::new(),
            updated_at: chrono::Utc::now(),
        }
    }
}

#[allow(dead_code)]
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LegacyLibraryState {
    pub version: Option<u32>,
    pub project_path: Option<String>,
    #[serde(rename = "lastMangaID")]
    pub last_manga_id: Option<String>,
    pub progress: Option<HashMap<String, MangaProgress>>,
}

impl LegacyLibraryState {
    pub fn migrated(self) -> Option<LibraryState> {
        let project_path = self.project_path.filter(|p| !p.is_empty())?;
        let id = Uuid::new_v4();
        let name = Path::new(&project_path)
            .file_name()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default();
        let record = StoredCollection {
            id,
            name,
            path: project_path,
            bookmark: None,
            last_manga_id: self.last_manga_id,
        };
        let mut progress = HashMap::new();
        progress.insert(id.to_string(), self.progress.unwrap_or_default());
        Some(LibraryState {
            version: 2,
            collections: vec![record],
            selected_collection_id: Some(id),
            progress,
            updated_at: chrono::Utc::now(),
        })
    }
}

#[derive(Clone, Debug)]
pub struct StateStore {
    pub directory: PathBuf,
}

impl StateStore {
    pub fn new(directory: PathBuf) -> Self {
        Self { directory }
    }

    pub fn state_path(&self) -> PathBuf {
        self.directory.join("state.json")
    }

    pub fn backup_path(&self) -> PathBuf {
        self.directory.join("state.json.bak")
    }

    pub fn load(&self) -> Option<LibraryState> {
        let state_path = self.state_path();
        if !state_path.exists() {
            return self.restore_backup_if_present();
        }

        if let Ok(bytes) = std::fs::read(&state_path)
            && let Some(state) = Self::decode(&bytes)
        {
            return Some(state);
        }

        log::error!("state.json could not be decoded; attempting backup");
        self.quarantine_corrupt_state();
        self.restore_backup_if_present()
    }

    fn restore_backup_if_present(&self) -> Option<LibraryState> {
        let backup_path = self.backup_path();
        let Ok(backup_bytes) = std::fs::read(&backup_path) else {
            return None;
        };
        let backup = Self::decode(&backup_bytes)?;
        if let Err(e) = Self::atomic_write(&self.state_path(), &backup_bytes) {
            log::error!("Could not restore state.json from backup: {e}");
        } else {
            log::info!("Restored state.json from state.json.bak");
        }
        Some(backup)
    }

    pub fn write(&self, state: &LibraryState) -> std::io::Result<()> {
        std::fs::create_dir_all(&self.directory)?;
        let data = Self::encode(state).map_err(std::io::Error::other)?;
        let state_path = self.state_path();
        let backup_path = self.backup_path();

        if state_path.exists()
            && let Ok(existing) = std::fs::read(&state_path)
            && Self::decode(&existing).is_some()
        {
            if backup_path.exists() {
                let _ = std::fs::remove_file(&backup_path);
            }
            if let Err(e) = std::fs::copy(&state_path, &backup_path) {
                log::error!("Could not refresh state.json.bak: {e}");
            }
        }

        Self::atomic_write(&state_path, &data)
    }

    fn atomic_write(path: &Path, data: &[u8]) -> std::io::Result<()> {
        let tmp = path.with_extension(format!("tmp-{}", Uuid::new_v4()));
        std::fs::write(&tmp, data)?;
        std::fs::rename(&tmp, path)?;
        Ok(())
    }

    fn quarantine_corrupt_state(&self) {
        let ts = chrono::Utc::now().timestamp();
        let short = &Uuid::new_v4().to_string()[..8];
        let dest = self
            .directory
            .join(format!("state.json.corrupt-{ts}-{short}"));
        if dest.exists() {
            let _ = std::fs::remove_file(&dest);
        }
        if let Err(e) = std::fs::rename(self.state_path(), &dest) {
            log::error!("Could not preserve unreadable state.json: {e}");
        } else {
            log::info!("Moved unreadable state.json to {}", dest.display());
        }
    }

    pub fn decode(data: &[u8]) -> Option<LibraryState> {
        if let Ok(state) = serde_json::from_slice::<LibraryState>(data)
            && state.version >= 2
        {
            return Some(state);
        }
        if let Ok(legacy) = serde_json::from_slice::<LegacyLibraryState>(data) {
            return legacy.migrated();
        }
        None
    }

    pub fn encode(state: &LibraryState) -> serde_json::Result<Vec<u8>> {
        serde_json::to_vec_pretty(state)
    }
}

pub struct StatePersistence;

impl StatePersistence {
    pub fn directory() -> PathBuf {
        #[cfg(target_os = "macos")]
        {
            let home = std::env::var_os("HOME")
                .map(PathBuf::from)
                .unwrap_or_else(|| PathBuf::from("."));
            home.join("Library/Application Support/Komafold")
        }
        #[cfg(target_os = "windows")]
        {
            std::env::var_os("LOCALAPPDATA")
                .or_else(|| std::env::var_os("APPDATA"))
                .map(PathBuf::from)
                .or_else(|| {
                    std::env::var_os("USERPROFILE")
                        .map(|h| PathBuf::from(h).join("AppData").join("Local"))
                })
                .unwrap_or_else(|| PathBuf::from("."))
                .join("Komafold")
        }
        #[cfg(not(any(target_os = "macos", target_os = "windows")))]
        {
            let home = std::env::var_os("HOME")
                .map(PathBuf::from)
                .unwrap_or_else(|| PathBuf::from("."));
            std::env::var_os("XDG_CONFIG_HOME")
                .map(PathBuf::from)
                .filter(|p| !p.as_os_str().is_empty())
                .unwrap_or_else(|| home.join(".config"))
                .join("komafold")
        }
    }

    pub fn store() -> StateStore {
        StateStore::new(Self::directory())
    }

    fn write_lock() -> &'static Mutex<()> {
        static LOCK: OnceLock<Mutex<()>> = OnceLock::new();
        LOCK.get_or_init(|| Mutex::new(()))
    }

    fn save_seq() -> &'static AtomicU64 {
        static SEQ: AtomicU64 = AtomicU64::new(0);
        &SEQ
    }

    fn save_sender() -> &'static Mutex<mpsc::Sender<(u64, LibraryState)>> {
        static SENDER: OnceLock<Mutex<mpsc::Sender<(u64, LibraryState)>>> = OnceLock::new();
        SENDER.get_or_init(|| {
            let (tx, rx) = mpsc::channel::<(u64, LibraryState)>();
            let _ = std::thread::Builder::new()
                .name("komafold-save".into())
                .spawn(move || {
                    while let Ok(mut latest) = rx.recv() {
                        // Drain any newer queued states so stale snapshots are skipped.
                        while let Ok(newer) = rx.try_recv() {
                            latest = newer;
                        }
                        let _guard = Self::write_lock().lock().unwrap_or_else(|e| e.into_inner());
                        if latest.0 == Self::save_seq().load(Ordering::SeqCst)
                            && let Err(e) = Self::store().write(&latest.1)
                        {
                            log::error!("Could not save library state: {e}");
                        }
                    }
                });
            Mutex::new(tx)
        })
    }

    pub fn load() -> Option<LibraryState> {
        Self::store().load()
    }

    pub fn save_queued(state: LibraryState) {
        let seq = Self::save_seq().fetch_add(1, Ordering::SeqCst) + 1;
        if let Ok(tx) = Self::save_sender().lock() {
            let _ = tx.send((seq, state));
        }
    }

    pub fn save_synchronously(state: &LibraryState) {
        Self::save_seq().fetch_add(1, Ordering::SeqCst);
        let _guard = Self::write_lock().lock().unwrap_or_else(|e| e.into_inner());
        if let Err(e) = Self::store().write(state) {
            log::error!("Could not save library state: {e}");
        }
    }
}

fn default_true() -> bool {
    true
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppPreferences {
    pub sort: LibrarySort,
    pub sort_order: LibrarySortOrder,
    pub layout_mode: LayoutMode,
    pub fit_mode: FitMode,
    pub direction: ReadingDirection,
    pub cover_page_offset: bool,
    #[serde(skip, default = "default_true")]
    pub persistence_enabled: bool,
}

impl Default for AppPreferences {
    fn default() -> Self {
        Self {
            sort: LibrarySort::Name,
            sort_order: LibrarySort::Name.default_order(),
            layout_mode: LayoutMode::Single,
            fit_mode: FitMode::FitHeight,
            direction: ReadingDirection::Rtl,
            cover_page_offset: true,
            persistence_enabled: true,
        }
    }
}

impl AppPreferences {
    fn path() -> PathBuf {
        StatePersistence::directory().join("preferences.json")
    }

    pub fn load() -> Self {
        let path = Self::path();
        if let Ok(bytes) = std::fs::read(&path)
            && let Ok(mut prefs) = serde_json::from_slice::<Self>(&bytes)
        {
            prefs.persistence_enabled = true;
            return prefs;
        }
        Self::default()
    }

    pub fn save(&self) {
        if !self.persistence_enabled {
            return;
        }
        let dir = StatePersistence::directory();
        let _ = std::fs::create_dir_all(&dir);
        if let Ok(bytes) = serde_json::to_vec_pretty(self) {
            let path = Self::path();
            let tmp = path.with_extension("tmp");
            if std::fs::write(&tmp, bytes).is_ok() {
                let _ = std::fs::rename(&tmp, &path);
            }
        }
    }
}
