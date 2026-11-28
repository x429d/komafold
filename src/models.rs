use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use uuid::Uuid;

/// Where the pixels of a single page come from.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum PageSource {
    /// An image file inside a folder.
    ImageFile(PathBuf),
    /// An image entry inside a `.cbz`/`.cbr`/`.zip`/`.rar` archive.
    ArchiveEntry { archive: PathBuf, entry: String },
    /// A rendered page of a PDF document (0-based page index).
    PdfPage { pdf: PathBuf, page_index: usize },
}

impl PageSource {
    pub fn cache_key(&self) -> String {
        match self {
            PageSource::ImageFile(path) => format!("file:{}", path.display()),
            PageSource::ArchiveEntry { archive, entry } => {
                format!("archive:{}#{}", archive.display(), entry)
            }
            PageSource::PdfPage { pdf, page_index } => {
                format!("pdf:{}#{}", pdf.display(), page_index)
            }
        }
    }

    pub fn display_name(&self) -> String {
        match self {
            PageSource::ImageFile(path) => path
                .file_name()
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_else(|| path.display().to_string()),
            PageSource::ArchiveEntry { entry, .. } => Path::new(entry)
                .file_name()
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_else(|| entry.clone()),
            PageSource::PdfPage { pdf, page_index } => {
                let stem = pdf
                    .file_stem()
                    .map(|s| s.to_string_lossy().into_owned())
                    .unwrap_or_else(|| "PDF".to_owned());
                format!("{stem} · {}", page_index + 1)
            }
        }
    }

    pub fn is_pdf(&self) -> bool {
        matches!(self, PageSource::PdfPage { .. })
    }

    pub fn container_path(&self) -> &Path {
        match self {
            PageSource::ImageFile(path) => path,
            PageSource::ArchiveEntry { archive, .. } => archive,
            PageSource::PdfPage { pdf, .. } => pdf,
        }
    }
}

/// Detail level for pages that have to be rendered instead of decoded (PDFs).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PageRenderQuality {
    Standard,
    High,
}

impl PageRenderQuality {
    pub fn cache_suffix(self) -> &'static str {
        match self {
            PageRenderQuality::Standard => "standard",
            PageRenderQuality::High => "high",
        }
    }
}

/// Formats and naming rules shared by the folder scanner and archive readers.
pub struct PageFormat;

impl PageFormat {
    pub const IMAGE_EXTENSIONS: &'static [&'static str] =
        &["webp", "jpg", "jpeg", "png", "avif", "heic", "jxl"];
    pub const ARCHIVE_EXTENSIONS: &'static [&'static str] = &["cbz", "cbr", "zip", "rar"];
    pub const PDF_EXTENSIONS: &'static [&'static str] = &["pdf"];
    pub const TEMP_DOWNLOAD_EXTENSIONS: &'static [&'static str] = &[
        "crdownload",
        "download",
        "part",
        "partial",
        "tmp",
        "temp",
        "aria2",
        "!ut",
        "!qb",
        "filepart",
        "opdownload",
    ];

    pub fn is_temporary_download_name(name: &str) -> bool {
        let ext = Path::new(name)
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| e.to_ascii_lowercase());
        ext.is_some_and(|e| Self::TEMP_DOWNLOAD_EXTENSIONS.contains(&e.as_str()))
    }

    pub fn is_image_file(path: &Path) -> bool {
        path.file_name()
            .and_then(|n| n.to_str())
            .is_some_and(Self::is_image_name)
    }

    pub fn is_image_name(name: &str) -> bool {
        if Self::is_hidden_name(name) {
            return false;
        }
        let ext = Path::new(name)
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| e.to_ascii_lowercase());
        ext.is_some_and(|e| Self::IMAGE_EXTENSIONS.contains(&e.as_str()))
    }

    pub fn is_comic_file(path: &Path) -> bool {
        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| e.to_ascii_lowercase());
        ext.is_some_and(|e| {
            Self::ARCHIVE_EXTENSIONS.contains(&e.as_str())
                || Self::PDF_EXTENSIONS.contains(&e.as_str())
        })
    }

    pub fn is_pdf(path: &Path) -> bool {
        path.extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| e.eq_ignore_ascii_case("pdf"))
    }

    pub fn is_hidden_name(name: &str) -> bool {
        name.is_empty() || name.starts_with('.') || name == "__MACOSX"
    }

    pub fn normalized_entry_path(path: &str) -> String {
        let mut value = path.replace('\\', "/");
        while let Some(stripped) = value.strip_prefix("./") {
            value = stripped.to_owned();
        }
        while let Some(stripped) = value.strip_prefix('/') {
            value = stripped.to_owned();
        }
        value
    }

    pub fn is_safe_entry_path(path: &str) -> bool {
        let slashed = path.replace('\\', "/");
        if slashed.starts_with('/') {
            return false;
        }
        let normalized = Self::normalized_entry_path(path);
        if normalized.is_empty() {
            return false;
        }
        for component in normalized.split('/') {
            if component.is_empty() || component == "." || component == ".." {
                return false;
            }
            if Self::is_hidden_name(component) {
                return false;
            }
        }
        true
    }

    pub fn is_image_entry(entry: &str) -> bool {
        if !Self::is_safe_entry_path(entry) {
            return false;
        }
        let name = Path::new(entry)
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("");
        Self::is_image_name(name)
    }

    /// Pages are sorted by file stem without extension, then full path.
    pub fn page_order(lhs: &str, rhs: &str) -> std::cmp::Ordering {
        let left_file = Path::new(lhs)
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or(lhs);
        let right_file = Path::new(rhs)
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or(rhs);
        let left_stem = Path::new(left_file)
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or(left_file);
        let right_stem = Path::new(right_file)
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or(right_file);

        let stems = crate::core::ordering::localized_standard_compare(left_stem, right_stem);
        if stems != std::cmp::Ordering::Equal {
            return stems;
        }
        let paths = crate::core::ordering::localized_standard_compare(lhs, rhs);
        if paths != std::cmp::Ordering::Equal {
            return paths;
        }
        lhs.cmp(rhs)
    }
}

/// A single page of a chapter.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct PageItem {
    pub source: PageSource,
}

impl PageItem {
    pub fn new(source: PageSource) -> Self {
        Self { source }
    }

    pub fn from_path(path: PathBuf) -> Self {
        Self {
            source: PageSource::ImageFile(path),
        }
    }

    #[allow(dead_code)]
    pub fn name(&self) -> String {
        match &self.source {
            PageSource::ImageFile(path) => path
                .file_stem()
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_default(),
            PageSource::ArchiveEntry { entry, .. } => Path::new(entry)
                .file_stem()
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_default(),
            PageSource::PdfPage { page_index, .. } => format!("{}", page_index + 1),
        }
    }
}

/// A page ready to be rendered. `pixel_size` always holds the upright size.
#[derive(Clone, Debug, PartialEq)]
pub struct PageSlot {
    pub source: PageSource,
    pub pixel_size: [f32; 2],
}

impl PageSlot {
    pub fn new(source: PageSource, pixel_size: [f32; 2]) -> Self {
        Self { source, pixel_size }
    }

    pub fn is_wide(&self) -> bool {
        self.pixel_size[0] > self.pixel_size[1] * 1.02
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChapterItem {
    pub id: String,
    pub title: String,
    pub container_path: PathBuf,
    pub pages: Vec<PageItem>,
}

impl ChapterItem {
    pub fn page_count(&self) -> usize {
        self.pages.len()
    }

    pub fn first_page_source(&self) -> Option<&PageSource> {
        self.pages.first().map(|p| &p.source)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MangaItem {
    pub id: String,
    pub title: String,
    pub container_path: PathBuf,
    pub chapters: Vec<ChapterItem>,
    pub added_at: Option<i64>,
    pub modified_at: Option<i64>,
}

impl MangaItem {
    pub fn chapter_count(&self) -> usize {
        self.chapters.len()
    }

    pub fn page_count(&self) -> usize {
        self.chapters.iter().map(|c| c.page_count()).sum()
    }

    pub fn cover_source(&self) -> Option<&PageSource> {
        self.chapters.first().and_then(|c| c.first_page_source())
    }

    pub fn has_same_content(&self, other: &Self) -> bool {
        self.id == other.id
            && self.title == other.title
            && self.container_path == other.container_path
            && self.added_at == other.added_at
            && self.modified_at == other.modified_at
            && self.chapters == other.chapters
    }
}

#[allow(dead_code)]
#[derive(Clone, Debug)]
pub struct ProjectSnapshot {
    pub project_path: PathBuf,
    pub name: String,
    pub mangas: Vec<MangaItem>,
}

#[derive(Clone, Debug)]
pub struct MangaCollection {
    pub id: Uuid,
    pub name: String,
    pub directory_path: PathBuf,
    pub mangas: Vec<MangaItem>,
    pub is_available: bool,
    pub last_manga_id: Option<String>,
    pub bookmark: Option<String>,
}

#[allow(dead_code)]
impl MangaCollection {
    pub fn manga_count(&self) -> usize {
        self.mangas.len()
    }

    pub fn chapter_count(&self) -> usize {
        self.mangas.iter().map(|m| m.chapter_count()).sum()
    }

    pub fn page_count(&self) -> usize {
        self.mangas.iter().map(|m| m.page_count()).sum()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReadingStatus {
    Unread,
    Reading,
    Completed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum LibraryFilter {
    All,
    Reading,
    Completed,
}

#[allow(dead_code)]
impl LibraryFilter {
    pub const ALL: [LibraryFilter; 3] = [
        LibraryFilter::All,
        LibraryFilter::Reading,
        LibraryFilter::Completed,
    ];
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum LibrarySortOrder {
    Ascending,
    Descending,
}

impl LibrarySortOrder {
    pub fn toggled(self) -> Self {
        match self {
            LibrarySortOrder::Ascending => LibrarySortOrder::Descending,
            LibrarySortOrder::Descending => LibrarySortOrder::Ascending,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum LibrarySort {
    Name,
    DateAdded,
    DateModified,
    Recent,
    ChapterCount,
    PageCount,
    Progress,
}

impl LibrarySort {
    pub const ALL: [LibrarySort; 7] = [
        LibrarySort::Name,
        LibrarySort::DateAdded,
        LibrarySort::DateModified,
        LibrarySort::Recent,
        LibrarySort::ChapterCount,
        LibrarySort::PageCount,
        LibrarySort::Progress,
    ];

    pub fn default_order(self) -> LibrarySortOrder {
        match self {
            LibrarySort::Name => LibrarySortOrder::Ascending,
            _ => LibrarySortOrder::Descending,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChapterProgress {
    pub page_index: usize,
    pub is_completed: bool,
    pub updated_at: chrono::DateTime<chrono::Utc>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MangaProgress {
    #[serde(default)]
    pub chapters: std::collections::HashMap<String, ChapterProgress>,
    #[serde(default, rename = "lastChapterID")]
    pub last_chapter_id: Option<String>,
    #[serde(default = "default_distant_past")]
    pub updated_at: chrono::DateTime<chrono::Utc>,
}

fn default_distant_past() -> chrono::DateTime<chrono::Utc> {
    chrono::DateTime::<chrono::Utc>::MIN_UTC
}

impl Default for MangaProgress {
    fn default() -> Self {
        Self {
            chapters: std::collections::HashMap::new(),
            last_chapter_id: None,
            updated_at: default_distant_past(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum LayoutMode {
    Single,
    Spread,
    Webtoon,
}

impl LayoutMode {
    pub const ALL: [LayoutMode; 3] = [LayoutMode::Single, LayoutMode::Spread, LayoutMode::Webtoon];

    pub fn shortcut_key(self) -> &'static str {
        match self {
            LayoutMode::Single => "1",
            LayoutMode::Spread => "2",
            LayoutMode::Webtoon => "3",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum FitMode {
    FitHeight,
    FitWidth,
    Original,
}

impl FitMode {
    pub const ALL: [FitMode; 3] = [FitMode::FitHeight, FitMode::FitWidth, FitMode::Original];

    pub fn shortcut_key(self) -> &'static str {
        match self {
            FitMode::FitHeight => "H",
            FitMode::FitWidth => "W",
            FitMode::Original => "O",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ReadingDirection {
    Ltr,
    Rtl,
}

#[allow(dead_code)]
impl ReadingDirection {
    pub const ALL: [ReadingDirection; 2] = [ReadingDirection::Ltr, ReadingDirection::Rtl];

    pub fn short_title(self) -> &'static str {
        match self {
            ReadingDirection::Ltr => "LTR",
            ReadingDirection::Rtl => "RTL",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct ReaderSpread {
    pub id: usize,
    pub page_indices: Vec<usize>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ComputedPageLayout {
    pub container_size: [f32; 2],
    pub surface_rect: [f32; 4],
    pub page_rects: Vec<[f32; 4]>,
    pub scale: f32,
}
