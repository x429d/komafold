use crate::core::localization::{LocKey, tf1};
use crate::models::PageFormat;
use sha2::{Digest, Sha256};
use std::collections::{HashMap, HashSet};
use std::fs::File;
use std::io::{Read, Seek};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, SystemTime};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ComicArchiveFormat {
    Zip,
    Rar,
}

#[allow(dead_code)]
#[derive(Clone, Debug)]
pub enum ArchiveError {
    Unreadable(PathBuf),
    NotAnArchive(PathBuf),
    Encrypted(PathBuf),
    UnsupportedCompression(PathBuf, u16),
    Corrupt(PathBuf),
    EntryMissing(PathBuf, String),
    TooLarge(PathBuf),
    ToolUnavailable,
    ToolFailed(i32),
    PdfUnreadable(PathBuf),
}

impl std::fmt::Display for ArchiveError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ArchiveError::Unreadable(_) | ArchiveError::Corrupt(_) => {
                write!(
                    f,
                    "{}",
                    crate::core::localization::t(LocKey::ArchiveUnreadable)
                )
            }
            ArchiveError::NotAnArchive(_) | ArchiveError::UnsupportedCompression(_, _) => {
                write!(
                    f,
                    "{}",
                    crate::core::localization::t(LocKey::ArchiveUnsupported)
                )
            }
            ArchiveError::Encrypted(_) => {
                write!(
                    f,
                    "{}",
                    crate::core::localization::t(LocKey::ArchiveEncrypted)
                )
            }
            ArchiveError::EntryMissing(_, entry) => {
                write!(f, "{}", tf1(LocKey::ArchiveEntryMissing, entry))
            }
            ArchiveError::TooLarge(_) => {
                write!(
                    f,
                    "{}",
                    crate::core::localization::t(LocKey::ArchiveTooLarge)
                )
            }
            ArchiveError::ToolUnavailable => {
                write!(
                    f,
                    "{}",
                    crate::core::localization::t(LocKey::ArchiveToolUnavailable)
                )
            }
            ArchiveError::ToolFailed(_) => {
                write!(
                    f,
                    "{}",
                    crate::core::localization::t(LocKey::ArchiveUnreadable)
                )
            }
            ArchiveError::PdfUnreadable(_) => {
                write!(f, "{}", crate::core::localization::t(LocKey::PdfUnreadable))
            }
        }
    }
}

impl std::error::Error for ArchiveError {}

pub struct ArchiveFormat;

impl ArchiveFormat {
    pub fn detect(path: &Path) -> Result<ComicArchiveFormat, ArchiveError> {
        let mut file =
            File::open(path).map_err(|_| ArchiveError::Unreadable(path.to_path_buf()))?;
        let mut magic = [0u8; 8];
        let n = file
            .read(&mut magic)
            .map_err(|_| ArchiveError::Unreadable(path.to_path_buf()))?;
        if n >= 2 && magic[0] == 0x50 && magic[1] == 0x4B {
            return Ok(ComicArchiveFormat::Zip);
        }
        let rar_magic = [0x52, 0x61, 0x72, 0x21, 0x1A, 0x07];
        if n >= rar_magic.len() && magic[..rar_magic.len()] == rar_magic {
            return Ok(ComicArchiveFormat::Rar);
        }
        Err(ArchiveError::NotAnArchive(path.to_path_buf()))
    }
}

pub struct ZipArchiveReader;

impl ZipArchiveReader {
    const MAX_ENTRY_BYTES: u64 = 512 * 1024 * 1024;
    const MAX_ENTRY_COUNT: usize = 50_000;

    pub fn image_entries(path: &Path) -> Result<Vec<String>, ArchiveError> {
        let file = File::open(path).map_err(|_| ArchiveError::Unreadable(path.to_path_buf()))?;
        let mut archive = zip::ZipArchive::new(file).map_err(|e| match e {
            zip::result::ZipError::InvalidArchive(_) => {
                ArchiveError::NotAnArchive(path.to_path_buf())
            }
            _ => ArchiveError::Corrupt(path.to_path_buf()),
        })?;

        if archive.len() > Self::MAX_ENTRY_COUNT {
            return Err(ArchiveError::Corrupt(path.to_path_buf()));
        }

        let mut entries = Vec::new();
        let mut seen = HashSet::new();
        let mut encrypted_image_count = 0usize;
        let mut total_image_count = 0usize;

        for idx in 0..archive.len() {
            let entry = match archive.by_index_raw(idx) {
                Ok(e) => e,
                Err(_) => return Err(ArchiveError::Corrupt(path.to_path_buf())),
            };
            let normalized = PageFormat::normalized_entry_path(entry.name());
            if normalized.is_empty() || normalized.ends_with('/') {
                continue;
            }
            if PageFormat::is_image_entry(&normalized) {
                total_image_count += 1;
                if entry.encrypted() {
                    encrypted_image_count += 1;
                }
                if seen.insert(normalized.clone()) {
                    entries.push(normalized);
                }
            }
        }

        if total_image_count > 0 && encrypted_image_count == total_image_count {
            return Err(ArchiveError::Encrypted(path.to_path_buf()));
        }
        Ok(entries)
    }

    fn read_open_entry<R: Read>(
        path: &Path,
        entry: &mut zip::read::ZipFile<'_, R>,
    ) -> Result<Vec<u8>, ArchiveError> {
        if entry.size() > Self::MAX_ENTRY_BYTES {
            return Err(ArchiveError::TooLarge(path.to_path_buf()));
        }
        let mut buf = Vec::with_capacity(entry.size().min(16 * 1024 * 1024) as usize);
        let mut limited = entry.take(Self::MAX_ENTRY_BYTES + 1);
        limited
            .read_to_end(&mut buf)
            .map_err(|_| ArchiveError::Corrupt(path.to_path_buf()))?;
        if buf.len() as u64 > Self::MAX_ENTRY_BYTES {
            return Err(ArchiveError::TooLarge(path.to_path_buf()));
        }
        Ok(buf)
    }

    pub fn read_entry(path: &Path, target_entry: &str) -> Result<Vec<u8>, ArchiveError> {
        let file = File::open(path).map_err(|_| ArchiveError::Unreadable(path.to_path_buf()))?;
        let mut archive =
            zip::ZipArchive::new(file).map_err(|_| ArchiveError::Corrupt(path.to_path_buf()))?;

        if let Ok(mut entry) = archive.by_name(target_entry) {
            return Self::read_open_entry(path, &mut entry);
        }

        for idx in 0..archive.len() {
            let matches_name = {
                let raw = archive
                    .by_index_raw(idx)
                    .map_err(|_| ArchiveError::Corrupt(path.to_path_buf()))?;
                PageFormat::normalized_entry_path(raw.name()) == target_entry
            };
            if matches_name {
                let mut entry = archive.by_index(idx).map_err(|e| match e {
                    zip::result::ZipError::UnsupportedArchive(msg)
                        if msg.contains("Password") || msg.contains("encrypt") =>
                    {
                        ArchiveError::Encrypted(path.to_path_buf())
                    }
                    zip::result::ZipError::UnsupportedArchive(_) => {
                        ArchiveError::UnsupportedCompression(path.to_path_buf(), 0)
                    }
                    _ => ArchiveError::Corrupt(path.to_path_buf()),
                })?;
                return Self::read_open_entry(path, &mut entry);
            }
        }
        Err(ArchiveError::EntryMissing(
            path.to_path_buf(),
            target_entry.to_owned(),
        ))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum RarCliKind {
    Bsdtar,
    Unrar,
    SevenZip,
}

struct RarCli {
    path: PathBuf,
    kind: RarCliKind,
}

pub struct RarTool;

impl RarTool {
    const MAX_LISTING_BYTES: usize = 32 * 1024 * 1024;
    const MAX_ENTRY_BYTES: usize = 512 * 1024 * 1024;

    fn cli() -> Option<&'static RarCli> {
        static CLI: OnceLock<Option<RarCli>> = OnceLock::new();
        CLI.get_or_init(Self::resolve_cli).as_ref()
    }

    fn resolve_cli() -> Option<RarCli> {
        #[cfg(target_os = "macos")]
        {
            let sys = PathBuf::from("/usr/bin/bsdtar");
            if sys.is_file() {
                return Some(RarCli {
                    path: sys,
                    kind: RarCliKind::Bsdtar,
                });
            }
        }

        if let Some(p) = Self::find_in_path(&["bsdtar", "bsdtar.exe"]) {
            return Some(RarCli {
                path: p,
                kind: RarCliKind::Bsdtar,
            });
        }

        #[cfg(target_os = "windows")]
        {
            if let Some(sys_root) = std::env::var_os("SystemRoot") {
                let win_tar = PathBuf::from(sys_root).join("System32").join("tar.exe");
                if win_tar.is_file() && Self::is_bsdtar(&win_tar) {
                    return Some(RarCli {
                        path: win_tar,
                        kind: RarCliKind::Bsdtar,
                    });
                }
            }
            if let Some(p) = Self::find_in_path(&["tar.exe", "tar"])
                && Self::is_bsdtar(&p)
            {
                return Some(RarCli {
                    path: p,
                    kind: RarCliKind::Bsdtar,
                });
            }
        }

        #[cfg(not(target_os = "windows"))]
        if let Some(p) = Self::find_in_path(&["tar"])
            && Self::is_bsdtar(&p)
        {
            return Some(RarCli {
                path: p,
                kind: RarCliKind::Bsdtar,
            });
        }

        if let Some(p) = Self::find_in_path(&["unrar", "unrar.exe"]) {
            return Some(RarCli {
                path: p,
                kind: RarCliKind::Unrar,
            });
        }

        if let Some(p) = Self::find_in_path(&["7z", "7z.exe", "7zz", "7zz.exe"]) {
            return Some(RarCli {
                path: p,
                kind: RarCliKind::SevenZip,
            });
        }

        None
    }

    fn find_in_path(names: &[&str]) -> Option<PathBuf> {
        let path_var = std::env::var_os("PATH")?;
        for dir in std::env::split_paths(&path_var) {
            for name in names {
                let candidate = dir.join(name);
                if candidate.is_file() {
                    return Some(candidate);
                }
            }
        }
        None
    }

    fn is_bsdtar(path: &Path) -> bool {
        let mut cmd = Command::new(path);
        cmd.arg("--version")
            .stdin(Stdio::null())
            .stderr(Stdio::null())
            .stdout(Stdio::piped());
        Self::configure_command(&mut cmd);
        let Ok(out) = cmd.output() else {
            return false;
        };
        let text = String::from_utf8_lossy(&out.stdout);
        text.contains("bsdtar") || text.contains("libarchive")
    }

    fn configure_command(cmd: &mut Command) {
        #[cfg(target_os = "windows")]
        {
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            cmd.creation_flags(CREATE_NO_WINDOW);
        }
        #[cfg(not(target_os = "windows"))]
        let _ = cmd;
    }

    pub fn is_available() -> bool {
        Self::cli().is_some()
    }

    pub fn list(archive_path: &Path) -> Result<Vec<String>, ArchiveError> {
        let cli = Self::cli().ok_or(ArchiveError::ToolUnavailable)?;
        let path_str = archive_path.to_string_lossy();
        match cli.kind {
            RarCliKind::Bsdtar => {
                let out = Self::run(
                    cli,
                    archive_path,
                    &["-tf", &path_str],
                    true,
                    Self::MAX_LISTING_BYTES,
                )?;
                let text = String::from_utf8(out)
                    .map_err(|_| ArchiveError::Unreadable(archive_path.to_path_buf()))?;
                Ok(text
                    .lines()
                    .map(|l| l.trim_end_matches('\r').to_owned())
                    .filter(|l| !l.is_empty())
                    .collect())
            }
            RarCliKind::Unrar => {
                let out = Self::run(
                    cli,
                    archive_path,
                    &["lb", "--", &path_str],
                    true,
                    Self::MAX_LISTING_BYTES,
                )?;
                let text = String::from_utf8_lossy(&out);
                Ok(text
                    .lines()
                    .map(|l| l.trim_end_matches('\r').to_owned())
                    .filter(|l| !l.is_empty())
                    .collect())
            }
            RarCliKind::SevenZip => {
                let out = Self::run(
                    cli,
                    archive_path,
                    &["l", "-slt", "--", &path_str],
                    true,
                    Self::MAX_LISTING_BYTES,
                )?;
                let text = String::from_utf8_lossy(&out);
                let mut entries = Vec::new();
                let mut in_entries = false;
                let mut current_path: Option<String> = None;
                let mut is_dir = false;
                for raw in text.lines() {
                    let line = raw.trim_end_matches('\r');
                    if line == "----------" {
                        in_entries = true;
                        continue;
                    }
                    if !in_entries {
                        continue;
                    }
                    if line.is_empty() {
                        if let Some(p) = current_path.take()
                            && !is_dir
                            && !p.is_empty()
                        {
                            entries.push(p);
                        }
                        is_dir = false;
                    } else if let Some(p) = line.strip_prefix("Path = ") {
                        current_path = Some(p.to_owned());
                    } else if let Some(attrs) = line.strip_prefix("Attributes = ") {
                        is_dir = attrs.starts_with('D');
                    } else if line == "Folder = +" {
                        is_dir = true;
                    }
                }
                if let Some(p) = current_path.take()
                    && !is_dir
                    && !p.is_empty()
                {
                    entries.push(p);
                }
                Ok(entries)
            }
        }
    }

    pub fn data(archive_path: &Path, entry: &str) -> Result<Vec<u8>, ArchiveError> {
        let cli = Self::cli().ok_or(ArchiveError::ToolUnavailable)?;
        let path_str = archive_path.to_string_lossy();
        match cli.kind {
            RarCliKind::Bsdtar => {
                let escaped = Self::escaped_pattern(entry);
                Self::run(
                    cli,
                    archive_path,
                    &["-xOf", &path_str, "--", &escaped],
                    true,
                    Self::MAX_ENTRY_BYTES,
                )
            }
            RarCliKind::Unrar => Self::run(
                cli,
                archive_path,
                &["p", "-inul", "--", &path_str, entry],
                true,
                Self::MAX_ENTRY_BYTES,
            ),
            RarCliKind::SevenZip => Self::run(
                cli,
                archive_path,
                &["e", "-so", "--", &path_str, entry],
                true,
                Self::MAX_ENTRY_BYTES,
            ),
        }
    }

    pub fn extract_all(archive_path: &Path, dest: &Path) -> Result<(), ArchiveError> {
        let cli = Self::cli().ok_or(ArchiveError::ToolUnavailable)?;
        let path_str = archive_path.to_string_lossy();
        let dest_str = dest.to_string_lossy();
        match cli.kind {
            RarCliKind::Bsdtar => {
                Self::run(
                    cli,
                    archive_path,
                    &["-xf", &path_str, "-C", &dest_str],
                    false,
                    0,
                )?;
            }
            RarCliKind::Unrar => {
                let dest_dir = format!("{}{}", dest_str, std::path::MAIN_SEPARATOR);
                Self::run(
                    cli,
                    archive_path,
                    &["x", "-y", "-idq", "--", &path_str, &dest_dir],
                    false,
                    0,
                )?;
            }
            RarCliKind::SevenZip => {
                let out_flag = format!("-o{dest_str}");
                Self::run(
                    cli,
                    archive_path,
                    &["x", "-y", &out_flag, "--", &path_str],
                    false,
                    0,
                )?;
            }
        }
        Ok(())
    }

    fn escaped_pattern(entry: &str) -> String {
        let mut out = String::with_capacity(entry.len());
        for ch in entry.chars() {
            if matches!(ch, '\\' | '*' | '?' | '[' | ']') {
                out.push('\\');
            }
            out.push(ch);
        }
        out
    }

    fn run(
        cli: &RarCli,
        archive_path: &Path,
        args: &[&str],
        collect_output: bool,
        output_limit: usize,
    ) -> Result<Vec<u8>, ArchiveError> {
        let mut cmd = Command::new(&cli.path);
        cmd.args(args)
            .stdin(Stdio::null())
            .stderr(Stdio::null())
            .stdout(if collect_output {
                Stdio::piped()
            } else {
                Stdio::null()
            });
        Self::configure_command(&mut cmd);

        let mut child = cmd.spawn().map_err(|_| ArchiveError::ToolUnavailable)?;
        let mut output = Vec::new();
        let mut overflow = false;

        if collect_output && let Some(mut stdout) = child.stdout.take() {
            let mut buf = [0u8; 64 * 1024];
            loop {
                match stdout.read(&mut buf) {
                    Ok(0) => break,
                    Ok(n) => {
                        if output.len() + n > output_limit {
                            overflow = true;
                            let _ = child.kill();
                            break;
                        }
                        output.extend_from_slice(&buf[..n]);
                    }
                    Err(_) => {
                        let _ = child.kill();
                        let _ = child.wait();
                        return Err(ArchiveError::Unreadable(archive_path.to_path_buf()));
                    }
                }
            }
        }

        let status = child
            .wait()
            .map_err(|_| ArchiveError::Unreadable(archive_path.to_path_buf()))?;
        if overflow {
            return Err(ArchiveError::TooLarge(archive_path.to_path_buf()));
        }
        if !status.success() {
            return Err(ArchiveError::ToolFailed(status.code().unwrap_or(-1)));
        }
        Ok(output)
    }
}

pub struct ArchiveListing;

impl ArchiveListing {
    const CACHE_LIMIT: usize = 256;

    fn cache() -> &'static Mutex<HashMap<String, Vec<String>>> {
        static CACHE: OnceLock<Mutex<HashMap<String, Vec<String>>>> = OnceLock::new();
        CACHE.get_or_init(|| Mutex::new(HashMap::new()))
    }

    pub fn cache_key(path: &Path) -> String {
        let meta = std::fs::metadata(path).ok();
        let size = meta.as_ref().map(|m| m.len()).unwrap_or(0);
        let modified = meta
            .as_ref()
            .and_then(|m| m.modified().ok())
            .and_then(|t| t.duration_since(SystemTime::UNIX_EPOCH).ok())
            .map(|d| d.as_secs_f64())
            .unwrap_or(0.0);
        format!("{}|{}|{:.6}", path.display(), size, modified)
    }

    pub fn image_entries(path: &Path) -> Result<Vec<String>, ArchiveError> {
        let key = Self::cache_key(path);
        if let Ok(guard) = Self::cache().lock()
            && let Some(cached) = guard.get(&key)
        {
            return Ok(cached.clone());
        }

        let format = ArchiveFormat::detect(path)?;
        let raw_entries = match format {
            ComicArchiveFormat::Zip => ZipArchiveReader::image_entries(path)?,
            ComicArchiveFormat::Rar => {
                if !RarTool::is_available() {
                    return Err(ArchiveError::ToolUnavailable);
                }
                RarTool::list(path)?
            }
        };

        let mut seen = HashSet::new();
        let mut images: Vec<String> = raw_entries
            .into_iter()
            .map(|e| PageFormat::normalized_entry_path(&e))
            .filter(|e| !e.is_empty() && !e.ends_with('/') && PageFormat::is_image_entry(e))
            .filter(|e| seen.insert(e.clone()))
            .collect();
        images.sort_by(|a, b| PageFormat::page_order(a, b));

        if images.is_empty() {
            log::warn!("No image entries in {}", path.display());
        }

        if let Ok(mut guard) = Self::cache().lock() {
            if guard.len() >= Self::CACHE_LIMIT {
                guard.clear();
            }
            guard.insert(key, images.clone());
        }

        Ok(images)
    }
}

pub struct ArchiveStore {
    formats: Mutex<HashMap<String, ComicArchiveFormat>>,
    extraction_locks: Mutex<HashMap<String, Arc<Mutex<()>>>>,
}

impl ArchiveStore {
    const READY_MARKER: &'static str = ".komafold-ready";
    const MAX_CACHE_BYTES: u64 = 2 * 1024 * 1024 * 1024;
    const MAX_CACHE_AGE: Duration = Duration::from_secs(14 * 24 * 60 * 60);

    pub fn shared() -> &'static Self {
        static STORE: OnceLock<ArchiveStore> = OnceLock::new();
        STORE.get_or_init(|| ArchiveStore {
            formats: Mutex::new(HashMap::new()),
            extraction_locks: Mutex::new(HashMap::new()),
        })
    }

    fn format_for(&self, path: &Path) -> Result<ComicArchiveFormat, ArchiveError> {
        let key = ArchiveListing::cache_key(path);
        if let Ok(guard) = self.formats.lock()
            && let Some(&fmt) = guard.get(&key)
        {
            return Ok(fmt);
        }
        let fmt = ArchiveFormat::detect(path)?;
        if let Ok(mut guard) = self.formats.lock() {
            if guard.len() >= 256 {
                guard.clear();
            }
            guard.insert(key, fmt);
        }
        Ok(fmt)
    }

    pub fn image_data(&self, source: &crate::models::PageSource) -> Result<Vec<u8>, ArchiveError> {
        let crate::models::PageSource::ArchiveEntry { archive, entry } = source else {
            return Err(ArchiveError::EntryMissing(
                source.container_path().to_path_buf(),
                source.display_name(),
            ));
        };

        match self.format_for(archive)? {
            ComicArchiveFormat::Zip => ZipArchiveReader::read_entry(archive, entry),
            ComicArchiveFormat::Rar => {
                if let Some(extracted) = self.extracted_file(archive, entry)
                    && let Ok(bytes) = std::fs::read(&extracted)
                {
                    return Ok(bytes);
                }
                RarTool::data(archive, entry)
            }
        }
    }

    pub fn prepare(&self, sources: &[crate::models::PageSource]) {
        let mut rar_archives = HashSet::new();
        for source in sources {
            if let crate::models::PageSource::ArchiveEntry { archive, .. } = source
                && self.format_for(archive).ok() == Some(ComicArchiveFormat::Rar)
            {
                rar_archives.insert(archive.clone());
            }
        }

        for archive in rar_archives {
            let key = Self::storage_key(&archive);
            if Self::is_prepared_key(&key) {
                continue;
            }
            let lock = {
                let mut map = self
                    .extraction_locks
                    .lock()
                    .unwrap_or_else(|e| e.into_inner());
                map.entry(key.clone())
                    .or_insert_with(|| Arc::new(Mutex::new(())))
                    .clone()
            };
            let _guard = lock.lock().unwrap_or_else(|e| e.into_inner());
            if !Self::is_prepared_key(&key)
                && let Err(e) = Self::extract(&archive, &key)
            {
                log::error!("Could not extract {}: {e}", archive.display());
            }
        }
    }

    fn extracted_file(&self, archive: &Path, entry: &str) -> Option<PathBuf> {
        let root = Self::cache_root()?;
        let dir = root.join(Self::storage_key(archive));
        if !Self::is_prepared_dir(&dir) {
            return None;
        }
        let candidate = dir.join(entry);
        let canon_dir = std::fs::canonicalize(&dir).ok()?;
        let canon_file = std::fs::canonicalize(&candidate).ok()?;
        if canon_file.starts_with(&canon_dir) && canon_file.is_file() {
            Some(canon_file)
        } else {
            None
        }
    }

    fn extract(archive: &Path, key: &str) -> Result<(), ArchiveError> {
        let root =
            Self::cache_root().ok_or_else(|| ArchiveError::Unreadable(archive.to_path_buf()))?;
        let dest = root.join(key);
        if Self::is_prepared_dir(&dest) {
            return Ok(());
        }
        std::fs::create_dir_all(&root)
            .map_err(|_| ArchiveError::Unreadable(archive.to_path_buf()))?;

        let temp = root.join(format!(".extract-{key}-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&temp)
            .map_err(|_| ArchiveError::Unreadable(archive.to_path_buf()))?;

        let res = (|| -> Result<(), ArchiveError> {
            RarTool::extract_all(archive, &temp)?;
            Self::validate_extracted_tree(&temp, archive)?;
            std::fs::write(temp.join(Self::READY_MARKER), [])
                .map_err(|_| ArchiveError::Unreadable(archive.to_path_buf()))?;
            if dest.exists() {
                let _ = std::fs::remove_dir_all(&dest);
            }
            std::fs::rename(&temp, &dest)
                .map_err(|_| ArchiveError::Unreadable(archive.to_path_buf()))?;
            Ok(())
        })();

        if res.is_err() {
            let _ = std::fs::remove_dir_all(&temp);
        } else {
            Self::prune_cache_if_needed();
        }
        res
    }

    fn validate_extracted_tree(dir: &Path, archive: &Path) -> Result<(), ArchiveError> {
        let mut stack = vec![dir.to_path_buf()];
        while let Some(current) = stack.pop() {
            let entries = std::fs::read_dir(&current)
                .map_err(|_| ArchiveError::Unreadable(archive.to_path_buf()))?;
            for entry in entries.flatten() {
                let path = entry.path();
                let meta = std::fs::symlink_metadata(&path)
                    .map_err(|_| ArchiveError::Corrupt(archive.to_path_buf()))?;
                if meta.file_type().is_symlink() {
                    log::warn!(
                        "Removed symlink {} from {}",
                        path.display(),
                        archive.display()
                    );
                    let _ = std::fs::remove_file(&path);
                } else if meta.is_dir() {
                    stack.push(path);
                }
            }
        }
        Ok(())
    }

    fn storage_key(path: &Path) -> String {
        let identity = ArchiveListing::cache_key(path);
        let mut hasher = Sha256::new();
        hasher.update(identity.as_bytes());
        hasher
            .finalize()
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect()
    }

    fn cache_root() -> Option<PathBuf> {
        #[cfg(target_os = "macos")]
        {
            let home = std::env::var_os("HOME")?;
            Some(PathBuf::from(home).join("Library/Caches/Komafold/Archives"))
        }
        #[cfg(target_os = "windows")]
        {
            let base = std::env::var_os("LOCALAPPDATA")
                .map(|p| PathBuf::from(p).join("Komafold").join("Cache"))
                .or_else(|| {
                    std::env::var_os("USERPROFILE").map(|h| {
                        PathBuf::from(h)
                            .join("AppData")
                            .join("Local")
                            .join("Komafold")
                            .join("Cache")
                    })
                })
                .unwrap_or_else(|| std::env::temp_dir().join("Komafold"));
            Some(base.join("Archives"))
        }
        #[cfg(not(any(target_os = "macos", target_os = "windows")))]
        {
            let base = std::env::var_os("XDG_CACHE_HOME")
                .map(PathBuf::from)
                .filter(|p| !p.as_os_str().is_empty())
                .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".cache")))
                .unwrap_or_else(std::env::temp_dir);
            Some(base.join("komafold").join("archives"))
        }
    }

    fn is_prepared_key(key: &str) -> bool {
        Self::cache_root().is_some_and(|root| Self::is_prepared_dir(&root.join(key)))
    }

    fn is_prepared_dir(dir: &Path) -> bool {
        dir.join(Self::READY_MARKER).is_file()
    }

    pub fn prune_cache_if_needed() {
        let Some(root) = Self::cache_root() else {
            return;
        };
        let Ok(entries) = std::fs::read_dir(&root) else {
            return;
        };
        let now = SystemTime::now();
        let mut dirs: Vec<(PathBuf, u64, SystemTime)> = Vec::new();
        for entry in entries.flatten() {
            let path = entry.path();
            if !path.is_dir() {
                continue;
            }
            let modified = entry
                .metadata()
                .ok()
                .and_then(|m| m.modified().ok())
                .unwrap_or(now);
            if now.duration_since(modified).unwrap_or(Duration::ZERO) > Self::MAX_CACHE_AGE {
                let _ = std::fs::remove_dir_all(&path);
                continue;
            }
            dirs.push((path.clone(), Self::dir_size(&path), modified));
        }
        let mut total: u64 = dirs.iter().map(|d| d.1).sum();
        if total <= Self::MAX_CACHE_BYTES {
            return;
        }
        dirs.sort_by_key(|d| d.2);
        for (path, bytes, _) in dirs {
            if total <= Self::MAX_CACHE_BYTES {
                break;
            }
            let _ = std::fs::remove_dir_all(&path);
            total = total.saturating_sub(bytes);
        }
    }

    fn dir_size(root: &Path) -> u64 {
        let mut total = 0u64;
        let mut stack = vec![root.to_path_buf()];
        while let Some(dir) = stack.pop() {
            let Ok(entries) = std::fs::read_dir(&dir) else {
                continue;
            };
            for entry in entries.flatten() {
                let Ok(meta) = entry.metadata() else {
                    continue;
                };
                if meta.is_dir() {
                    stack.push(entry.path());
                } else if meta.is_file() {
                    total = total.saturating_add(meta.len());
                }
            }
        }
        total
    }
}

#[allow(dead_code)]
/// Detect format of arbitrary bytes slice for quick unit tests.
pub fn is_zip_or_rar_header(bytes: &[u8]) -> Option<ComicArchiveFormat> {
    if bytes.len() >= 2 && bytes[0] == 0x50 && bytes[1] == 0x4B {
        Some(ComicArchiveFormat::Zip)
    } else if bytes.len() >= 6 && bytes[..6] == [0x52, 0x61, 0x72, 0x21, 0x1A, 0x07] {
        Some(ComicArchiveFormat::Rar)
    } else {
        None
    }
}

#[allow(dead_code)]
fn _seek_check<R: Read + Seek>(_r: R) {}
