use crate::core::archive::ArchiveListing;
use crate::core::localization::{LocKey, tf1};
use crate::core::macos_native::pdf_page_count;
use crate::core::ordering::localized_standard_compare;
use crate::models::{ChapterItem, MangaItem, PageFormat, PageItem, PageSource, ProjectSnapshot};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::UNIX_EPOCH;
use uuid::Uuid;

#[derive(Clone, Debug)]
pub enum LibraryScanError {
    Unreadable(PathBuf),
    NotADirectory(PathBuf),
}

impl std::fmt::Display for LibraryScanError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            LibraryScanError::Unreadable(path) => {
                let name = path
                    .file_name()
                    .map(|s| s.to_string_lossy().into_owned())
                    .unwrap_or_else(|| path.display().to_string());
                write!(f, "{}", tf1(LocKey::ScanUnreadable, name))
            }
            LibraryScanError::NotADirectory(path) => {
                let name = path
                    .file_name()
                    .map(|s| s.to_string_lossy().into_owned())
                    .unwrap_or_else(|| path.display().to_string());
                write!(f, "{}", tf1(LocKey::ScanNotDirectory, name))
            }
        }
    }
}

impl std::error::Error for LibraryScanError {}

#[derive(Default)]
pub struct ScanGeneration {
    generations: Mutex<HashMap<Uuid, u64>>,
}

impl ScanGeneration {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn begin(&self, id: Uuid) -> u64 {
        let mut guard = self.generations.lock().unwrap_or_else(|e| e.into_inner());
        let entry = guard.entry(id).or_insert(0);
        *entry = entry.wrapping_add(1);
        *entry
    }

    pub fn is_current(&self, id: Uuid, generation: u64) -> bool {
        let guard = self.generations.lock().unwrap_or_else(|e| e.into_inner());
        guard.get(&id).copied() == Some(generation)
    }

    pub fn invalidate(&self, id: Uuid) {
        let mut guard = self.generations.lock().unwrap_or_else(|e| e.into_inner());
        let entry = guard.entry(id).or_insert(0);
        *entry = entry.wrapping_add(1);
    }
}

struct DirEntryInfo {
    path: PathBuf,
    is_dir: bool,
    is_symlink: bool,
    created_at: Option<i64>,
    modified_at: Option<i64>,
}

pub struct LibraryScanner;

impl LibraryScanner {
    const MAX_DEPTH: usize = 8;

    pub fn scan(project_path: &Path) -> Result<ProjectSnapshot, LibraryScanError> {
        let root =
            std::fs::canonicalize(project_path).unwrap_or_else(|_| project_path.to_path_buf());
        let meta =
            std::fs::metadata(&root).map_err(|_| LibraryScanError::Unreadable(root.clone()))?;
        if !meta.is_dir() {
            return Err(LibraryScanError::NotADirectory(root));
        }

        let entries =
            Self::listing(&root).ok_or_else(|| LibraryScanError::Unreadable(root.clone()))?;

        let direct_images: Vec<&DirEntryInfo> = entries
            .iter()
            .filter(|e| !e.is_dir && PageFormat::is_image_file(&e.path))
            .collect();
        let direct_comics: Vec<&DirEntryInfo> = entries
            .iter()
            .filter(|e| !e.is_dir && PageFormat::is_comic_file(&e.path))
            .collect();
        let subdirs: Vec<&DirEntryInfo> = entries
            .iter()
            .filter(|e| e.is_dir && !e.is_symlink)
            .collect();
        let content_dirs: Vec<&DirEntryInfo> = subdirs
            .into_iter()
            .filter(|e| Self::contains_pages(&e.path, 0))
            .collect();

        let mut mangas = Vec::new();
        let root_is_manga = !direct_images.is_empty() && content_dirs.is_empty();

        if root_is_manga {
            let title = Self::file_name_str(&root);
            if let Some(manga) = Self::make_manga(
                &root,
                &root,
                &title,
                Self::creation_secs(&root),
                Self::modified_secs(&root),
            ) {
                mangas.push(manga);
            }
        } else {
            for entry in content_dirs {
                let title = Self::file_name_str(&entry.path);
                if let Some(manga) = Self::make_manga(
                    &entry.path,
                    &root,
                    &title,
                    entry.created_at,
                    entry.modified_at,
                ) {
                    mangas.push(manga);
                }
            }
            for file in direct_comics {
                if let Some(manga) = Self::make_standalone_manga(
                    &file.path,
                    &root,
                    file.created_at,
                    file.modified_at,
                ) {
                    mangas.push(manga);
                }
            }
        }

        mangas.sort_by(|a, b| localized_standard_compare(&a.title, &b.title));
        let name = Self::file_name_str(&root);
        Ok(ProjectSnapshot {
            project_path: root,
            name,
            mangas,
        })
    }

    fn make_manga(
        container: &Path,
        project_root: &Path,
        title: &str,
        added_at: Option<i64>,
        modified_at: Option<i64>,
    ) -> Option<MangaItem> {
        let rel = Self::relative_path(container, project_root);
        let id = if rel.is_empty() { ".".to_owned() } else { rel };

        let mut chapters: Vec<ChapterItem> =
            Self::collect_chapters(container, container, project_root, 0)
                .into_iter()
                .filter(|c| !c.pages.is_empty())
                .collect();
        chapters.sort_by(|a, b| localized_standard_compare(&a.title, &b.title));

        if chapters.is_empty() {
            return None;
        }

        let latest_chapter = chapters
            .iter()
            .filter_map(|c| Self::modified_secs(&c.container_path))
            .max();
        let effective_modified = [modified_at, latest_chapter].into_iter().flatten().max();

        Some(MangaItem {
            id,
            title: title.trim().to_owned(),
            container_path: container.to_path_buf(),
            chapters,
            added_at,
            modified_at: effective_modified,
        })
    }

    fn make_standalone_manga(
        file: &Path,
        project_root: &Path,
        added_at: Option<i64>,
        modified_at: Option<i64>,
    ) -> Option<MangaItem> {
        let title = file
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default();
        let chapter = Self::make_comic_chapter(file, project_root, &title)?;
        let rel = Self::relative_path(file, project_root);
        let id = if rel.is_empty() { ".".to_owned() } else { rel };
        Some(MangaItem {
            id,
            title: title.trim().to_owned(),
            container_path: file.to_path_buf(),
            chapters: vec![chapter],
            added_at,
            modified_at,
        })
    }

    fn collect_chapters(
        dir: &Path,
        manga_root: &Path,
        project_root: &Path,
        depth: usize,
    ) -> Vec<ChapterItem> {
        if depth > Self::MAX_DEPTH {
            log::warn!(
                "Stopped chapter scan at {}: depth limit {}",
                dir.display(),
                Self::MAX_DEPTH
            );
            return Vec::new();
        }

        let Some(entries) = Self::listing(dir) else {
            return Vec::new();
        };

        let mut images: Vec<&DirEntryInfo> = entries
            .iter()
            .filter(|e| !e.is_dir && PageFormat::is_image_file(&e.path))
            .collect();
        images.sort_by(|a, b| {
            PageFormat::page_order(&Self::file_name_str(&a.path), &Self::file_name_str(&b.path))
        });

        let mut comics: Vec<&DirEntryInfo> = entries
            .iter()
            .filter(|e| !e.is_dir && PageFormat::is_comic_file(&e.path))
            .collect();
        comics.sort_by(|a, b| {
            localized_standard_compare(&Self::file_name_str(&a.path), &Self::file_name_str(&b.path))
        });

        let mut subdirs: Vec<&DirEntryInfo> = entries
            .iter()
            .filter(|e| e.is_dir && !e.is_symlink)
            .collect();
        subdirs.sort_by(|a, b| {
            localized_standard_compare(&Self::file_name_str(&a.path), &Self::file_name_str(&b.path))
        });

        let subdirs_with_pages: Vec<&DirEntryInfo> = subdirs
            .into_iter()
            .filter(|s| Self::contains_pages(&s.path, depth + 1))
            .collect();

        let dir_is_chapter =
            !images.is_empty() && (subdirs_with_pages.is_empty() || images.len() >= 3);
        let mut chapters = Vec::new();

        if dir_is_chapter {
            let rel = Self::relative_path(dir, manga_root);
            let title = if rel.is_empty() {
                Self::file_name_str(dir)
            } else {
                rel
            };
            let chapter_rel = Self::relative_path(dir, project_root);
            let id = if chapter_rel.is_empty() {
                ".".to_owned()
            } else {
                chapter_rel
            };
            chapters.push(ChapterItem {
                id,
                title,
                container_path: dir.to_path_buf(),
                pages: images
                    .into_iter()
                    .map(|e| PageItem::from_path(e.path.clone()))
                    .collect(),
            });
        } else {
            for sub in subdirs_with_pages {
                chapters.extend(Self::collect_chapters(
                    &sub.path,
                    manga_root,
                    project_root,
                    depth + 1,
                ));
            }
        }

        for comic in comics {
            let rel = Self::relative_path(&comic.path, manga_root);
            let title = if rel.is_empty() {
                comic
                    .path
                    .file_stem()
                    .map(|s| s.to_string_lossy().into_owned())
                    .unwrap_or_default()
            } else {
                Self::strip_extension(&rel)
            };
            if let Some(chapter) = Self::make_comic_chapter(&comic.path, project_root, &title) {
                chapters.push(chapter);
            }
        }

        chapters
    }

    fn make_comic_chapter(file: &Path, project_root: &Path, title: &str) -> Option<ChapterItem> {
        let rel = Self::relative_path(file, project_root);
        let id = if rel.is_empty() { ".".to_owned() } else { rel };

        let pages: Vec<PageItem> = if PageFormat::is_pdf(file) {
            let count = pdf_page_count(file);
            if count == 0 {
                log::warn!("Could not read PDF {}", file.display());
                return None;
            }
            (0..count)
                .map(|idx| {
                    PageItem::new(PageSource::PdfPage {
                        pdf: file.to_path_buf(),
                        page_index: idx,
                    })
                })
                .collect()
        } else {
            match ArchiveListing::image_entries(file) {
                Ok(entries) => {
                    if entries.is_empty() {
                        return None;
                    }
                    entries
                        .into_iter()
                        .map(|entry| {
                            PageItem::new(PageSource::ArchiveEntry {
                                archive: file.to_path_buf(),
                                entry,
                            })
                        })
                        .collect()
                }
                Err(err) => {
                    log::warn!("Skipping archive {}: {err}", file.display());
                    return None;
                }
            }
        };

        if pages.is_empty() {
            return None;
        }

        Some(ChapterItem {
            id,
            title: title.to_owned(),
            container_path: file.to_path_buf(),
            pages,
        })
    }

    fn listing(dir: &Path) -> Option<Vec<DirEntryInfo>> {
        let read_dir = match std::fs::read_dir(dir) {
            Ok(rd) => rd,
            Err(e) => {
                log::error!("Could not list {}: {e}", dir.display());
                return None;
            }
        };

        let mut out = Vec::new();
        for entry in read_dir.flatten() {
            let path = entry.path();
            let name = entry.file_name().to_string_lossy().into_owned();
            if PageFormat::is_hidden_name(&name) {
                continue;
            }
            let Ok(sym_meta) = std::fs::symlink_metadata(&path) else {
                continue;
            };
            let is_symlink = sym_meta.file_type().is_symlink();
            let meta = std::fs::metadata(&path).unwrap_or(sym_meta);
            let created_at = meta
                .created()
                .ok()
                .or_else(|| meta.modified().ok())
                .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                .map(|d| d.as_secs() as i64);
            let modified_at = meta
                .modified()
                .ok()
                .or_else(|| meta.created().ok())
                .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                .map(|d| d.as_secs() as i64);

            out.push(DirEntryInfo {
                path,
                is_dir: meta.is_dir(),
                is_symlink,
                created_at,
                modified_at,
            });
        }
        Some(out)
    }

    fn contains_pages(dir: &Path, depth: usize) -> bool {
        if depth > Self::MAX_DEPTH {
            return false;
        }
        let Some(entries) = Self::listing(dir) else {
            return false;
        };
        if entries.iter().any(|e| {
            !e.is_dir && (PageFormat::is_image_file(&e.path) || PageFormat::is_comic_file(&e.path))
        }) {
            return true;
        }
        entries
            .iter()
            .any(|e| e.is_dir && !e.is_symlink && Self::contains_pages(&e.path, depth + 1))
    }

    fn creation_secs(path: &Path) -> Option<i64> {
        let meta = std::fs::metadata(path).ok()?;
        meta.created()
            .ok()
            .or_else(|| meta.modified().ok())
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map(|d| d.as_secs() as i64)
    }

    fn modified_secs(path: &Path) -> Option<i64> {
        let meta = std::fs::metadata(path).ok()?;
        meta.modified()
            .ok()
            .or_else(|| meta.created().ok())
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map(|d| d.as_secs() as i64)
    }

    pub fn relative_path(url: &Path, base: &Path) -> String {
        let Ok(rel) = url.strip_prefix(base) else {
            return String::new();
        };
        rel.components()
            .map(|c| c.as_os_str().to_string_lossy().into_owned())
            .collect::<Vec<_>>()
            .join("/")
    }

    fn file_name_str(path: &Path) -> String {
        path.file_name()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default()
    }

    fn strip_extension(rel: &str) -> String {
        let p = Path::new(rel);
        let stem = p.file_stem().and_then(|s| s.to_str()).unwrap_or("");
        match p.parent() {
            Some(parent) if !parent.as_os_str().is_empty() => {
                format!("{}/{stem}", parent.to_string_lossy())
            }
            _ => stem.to_owned(),
        }
    }
}
