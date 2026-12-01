use std::sync::OnceLock;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AppLanguage {
    English,
    Russian,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PluralCategory {
    One,
    Few,
    Many,
    Other,
}

#[allow(dead_code)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CountedNoun {
    Page,
    Chapter,
    Manga,
    Collection,
}

impl AppLanguage {
    pub fn from_code(code: &str) -> Option<Self> {
        let primary = code.split(['-', '_']).next().unwrap_or(code);
        if primary.eq_ignore_ascii_case("en") {
            Some(Self::English)
        } else if primary.eq_ignore_ascii_case("ru") {
            Some(Self::Russian)
        } else {
            None
        }
    }

    pub fn resolve(preferred: &[String]) -> Self {
        for identifier in preferred {
            if let Some(lang) = Self::from_code(identifier) {
                return lang;
            }
        }
        Self::English
    }

    pub fn system() -> Self {
        if let Ok(override_val) = std::env::var("KOMAFOLD_LANGUAGE")
            && let Some(lang) = Self::from_code(&override_val)
        {
            return lang;
        }
        if let Some(langs) = crate::core::macos_native::preferred_languages() {
            return Self::resolve(&langs);
        }
        if let Ok(lang) = std::env::var("LC_ALL").or_else(|_| std::env::var("LANG"))
            && let Some(resolved) = Self::from_code(&lang)
        {
            return resolved;
        }
        Self::English
    }

    pub fn plural_category(self, count: isize) -> PluralCategory {
        let value = count.unsigned_abs();
        match self {
            AppLanguage::English => {
                if value == 1 {
                    PluralCategory::One
                } else {
                    PluralCategory::Other
                }
            }
            AppLanguage::Russian => {
                let mod100 = value % 100;
                if (11..=14).contains(&mod100) {
                    return PluralCategory::Many;
                }
                match value % 10 {
                    1 => PluralCategory::One,
                    2..=4 => PluralCategory::Few,
                    _ => PluralCategory::Many,
                }
            }
        }
    }
}

impl CountedNoun {
    pub fn key(self, category: PluralCategory) -> LocKey {
        match (self, category) {
            (CountedNoun::Page, PluralCategory::One) => LocKey::CountPageOne,
            (CountedNoun::Page, PluralCategory::Few) => LocKey::CountPageFew,
            (CountedNoun::Page, PluralCategory::Many) => LocKey::CountPageMany,
            (CountedNoun::Page, PluralCategory::Other) => LocKey::CountPageOther,
            (CountedNoun::Chapter, PluralCategory::One) => LocKey::CountChapterOne,
            (CountedNoun::Chapter, PluralCategory::Few) => LocKey::CountChapterFew,
            (CountedNoun::Chapter, PluralCategory::Many) => LocKey::CountChapterMany,
            (CountedNoun::Chapter, PluralCategory::Other) => LocKey::CountChapterOther,
            (CountedNoun::Manga, PluralCategory::One) => LocKey::CountMangaOne,
            (CountedNoun::Manga, PluralCategory::Few) => LocKey::CountMangaFew,
            (CountedNoun::Manga, PluralCategory::Many) => LocKey::CountMangaMany,
            (CountedNoun::Manga, PluralCategory::Other) => LocKey::CountMangaOther,
            (CountedNoun::Collection, PluralCategory::One) => LocKey::CountCollectionOne,
            (CountedNoun::Collection, PluralCategory::Few) => LocKey::CountCollectionFew,
            (CountedNoun::Collection, PluralCategory::Many) => LocKey::CountCollectionMany,
            (CountedNoun::Collection, PluralCategory::Other) => LocKey::CountCollectionOther,
        }
    }

    pub fn compact_key(self) -> Option<LocKey> {
        match self {
            CountedNoun::Page => Some(LocKey::CompactPage),
            CountedNoun::Chapter => Some(LocKey::CompactChapter),
            CountedNoun::Manga | CountedNoun::Collection => None,
        }
    }
}

#[allow(dead_code)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum LocKey {
    // Common
    Ok,
    ErrorTitle,
    Refresh,
    CheckAgain,
    RevealInFinder,
    RemoveFromApp,
    AddCollection,
    RefreshCollection,
    DefaultCollectionName,
    FolderUnavailable,
    PreviousPage,
    NextPage,
    PreviousChapter,
    NextChapter,
    GoToPage,
    CloseWindow,
    MinimizeWindow,
    FullScreen,
    ZoomIn,
    ZoomOut,
    ResetZoom,
    BackToLibrary,
    OpenControls,

    // App menu
    MenuAbout,
    MenuHide,
    MenuHideOthers,
    MenuShowAll,
    MenuQuit,
    MenuFile,
    MenuAddCollection,
    MenuCloseReader,
    MenuEdit,
    MenuFind,
    MenuUndo,
    MenuRedo,
    MenuCut,
    MenuCopy,
    MenuPaste,
    MenuSelectAll,
    MenuReading,
    MenuView,
    MenuToggleSidebar,
    MenuActualSize,
    MenuWindow,
    MenuWindowZoom,
    MenuHelp,
    MenuReaderControls,

    // Welcome screen
    WelcomeTagline,
    WelcomeDescription,
    WelcomeHowItWorks,
    WelcomeFooter,
    StructureCollection,
    StructureAnyFolder,
    StructureManga,
    StructureNamedFolder,
    StructureChapter,
    StructureImagesOrSubfolders,

    // Library
    CollectionsHeader,
    CollectionHeader,
    SearchPlaceholder,
    AddCollectionHelp,
    RefreshCollectionHelp,
    CollectionActions,
    ScanningCollection,
    SelectCollection,
    SortByHelp,
    SortName,
    SortRecent,
    SortChapters,
    SortPages,
    SortProgress,
    SortDateAdded,
    SortDateModified,
    SortAscending,
    SortDescending,
    NothingFound,
    TryAnotherQuery,
    ResetFilters,
    ShowingRange,
    SearchQuote,
    EmptyNoManga,
    EmptyAddFolders,
    UnavailableCollectionTitle,
    Checking,

    // Filters and reading status
    FilterAll,
    FilterReading,
    FilterCompleted,
    StatusUnread,
    StatusReading,
    StatusCompleted,

    // Manga card
    Read,
    ContinueAction,
    Restart,
    ChaptersMenu,
    ChapterRange,
    MarkUnread,
    MarkRead,
    ContinueHeader,
    ContinueMeta,

    // Layout, fit and direction
    LayoutSingle,
    LayoutSpread,
    LayoutWebtoon,
    FitHeight,
    FitWidth,
    FitOriginal,
    FitHeightShort,
    FitWidthShort,
    DirectionLtr,
    DirectionRtl,

    // Reader sidebar
    Library,
    BackToLibraryHelp,
    Fit,
    Direction,
    CoverOffset,
    CoverOffsetHelp,
    Zoom,
    Mode,
    Page,
    ChapterPickerHelp,
    FitModeHelp,
    ZoomInHelp,
    ZoomOutHelp,
    ResetZoomHelp,
    GoToPageHelp,
    PreviousChapterHelp,
    NextChapterHelp,
    PreviousPageLeftHelp,
    NextPageLeftHelp,
    PreviousPageRightHelp,
    NextPageRightHelp,
    ControlsHelp,
    FullScreenHelp,

    // Reader overlays and toasts
    LoadingChapter,
    ChapterPickerTitle,
    ChapterPickerSearch,
    ChapterPickerEmpty,
    ChapterPickerFooter,
    PageEntryHint,
    OpenPageFailed,
    ToastLastChapter,
    ToastFirstChapter,
    ToastNextUp,
    ToastInvalidPage,

    // Window controls and sidebar toggle
    ExitFullScreenHelp,
    ShowSidebarHelp,
    HideSidebarHelp,

    // Shortcut cheat sheet
    HelpTitle,
    HelpSubtitle,
    HelpClose,
    HelpKeyboard,
    HelpMouse,
    HelpFooter,
    HelpPageBackForward,
    HelpPageReadingOrder,
    HelpScreenForward,
    HelpScreenBackward,
    HelpScrollWebtoon,
    HelpFirstLastPage,
    HelpChapterBackForward,
    HelpChapterList,
    HelpCoverOffset,
    HelpLayoutModes,
    HelpDirection,
    HelpFitModes,
    HelpZoom,
    HelpGoToPage,
    HelpFullScreen,
    HelpThisSheet,
    HelpToLibrary,
    HelpClickSides,
    HelpDoubleClickCenter,
    HelpSmartZoom,
    HelpWheel,
    HelpWheelAction,
    HelpCommandWheel,
    HelpZoomToCursor,
    HelpDrag,
    HelpDragAction,
    HelpSideButtons,
    HelpRightClick,
    HelpCommandMenu,
    HelpPinch,
    HelpPinchAction,
    HelpTwoFingerSwipe,
    HelpTwoFingerSwipeAction,
    HelpLeftEdge,
    HelpLeftEdgeAction,

    // Scan and decode errors
    ScanUnreadable,
    ScanNotDirectory,
    DecodeCannotOpen,
    DecodeCannotDecode,
    DecodeCannotReadSize,
    DecodeInvalidImage,
    ArchiveUnreadable,
    ArchiveUnsupported,
    ArchiveEncrypted,
    ArchiveEntryMissing,
    ArchiveTooLarge,
    ArchiveToolUnavailable,
    PdfUnreadable,

    // Pagination
    RangeEmpty,
    RangeLabel,

    // System panels and alerts
    AddCollectionsTitle,
    AddCollectionsMessage,
    AddCollectionsPrompt,
    AlreadyAdded,
    CollectionUnavailable,
    MissingProjectPath,

    // Counted nouns
    CountPageOne,
    CountPageFew,
    CountPageMany,
    CountPageOther,
    CountChapterOne,
    CountChapterFew,
    CountChapterMany,
    CountChapterOther,
    CountMangaOne,
    CountMangaFew,
    CountMangaMany,
    CountMangaOther,
    CountCollectionOne,
    CountCollectionFew,
    CountCollectionMany,
    CountCollectionOther,
    CompactPage,
    CompactChapter,
}

#[allow(dead_code)]
impl LocKey {
    pub const ALL: &'static [LocKey] = &[
        Self::Ok,
        Self::ErrorTitle,
        Self::Refresh,
        Self::CheckAgain,
        Self::RevealInFinder,
        Self::RemoveFromApp,
        Self::AddCollection,
        Self::RefreshCollection,
        Self::DefaultCollectionName,
        Self::FolderUnavailable,
        Self::PreviousPage,
        Self::NextPage,
        Self::PreviousChapter,
        Self::NextChapter,
        Self::GoToPage,
        Self::CloseWindow,
        Self::MinimizeWindow,
        Self::FullScreen,
        Self::ZoomIn,
        Self::ZoomOut,
        Self::ResetZoom,
        Self::BackToLibrary,
        Self::OpenControls,
        Self::MenuAbout,
        Self::MenuHide,
        Self::MenuHideOthers,
        Self::MenuShowAll,
        Self::MenuQuit,
        Self::MenuFile,
        Self::MenuAddCollection,
        Self::MenuCloseReader,
        Self::MenuEdit,
        Self::MenuFind,
        Self::MenuUndo,
        Self::MenuRedo,
        Self::MenuCut,
        Self::MenuCopy,
        Self::MenuPaste,
        Self::MenuSelectAll,
        Self::MenuReading,
        Self::MenuView,
        Self::MenuToggleSidebar,
        Self::MenuActualSize,
        Self::MenuWindow,
        Self::MenuWindowZoom,
        Self::MenuHelp,
        Self::MenuReaderControls,
        Self::WelcomeTagline,
        Self::WelcomeDescription,
        Self::WelcomeHowItWorks,
        Self::WelcomeFooter,
        Self::StructureCollection,
        Self::StructureAnyFolder,
        Self::StructureManga,
        Self::StructureNamedFolder,
        Self::StructureChapter,
        Self::StructureImagesOrSubfolders,
        Self::CollectionsHeader,
        Self::CollectionHeader,
        Self::SearchPlaceholder,
        Self::AddCollectionHelp,
        Self::RefreshCollectionHelp,
        Self::CollectionActions,
        Self::ScanningCollection,
        Self::SelectCollection,
        Self::SortByHelp,
        Self::SortName,
        Self::SortRecent,
        Self::SortChapters,
        Self::SortPages,
        Self::SortProgress,
        Self::SortDateAdded,
        Self::SortDateModified,
        Self::SortAscending,
        Self::SortDescending,
        Self::NothingFound,
        Self::TryAnotherQuery,
        Self::ResetFilters,
        Self::ShowingRange,
        Self::SearchQuote,
        Self::EmptyNoManga,
        Self::EmptyAddFolders,
        Self::UnavailableCollectionTitle,
        Self::Checking,
        Self::FilterAll,
        Self::FilterReading,
        Self::FilterCompleted,
        Self::StatusUnread,
        Self::StatusReading,
        Self::StatusCompleted,
        Self::Read,
        Self::ContinueAction,
        Self::Restart,
        Self::ChaptersMenu,
        Self::ChapterRange,
        Self::MarkUnread,
        Self::MarkRead,
        Self::ContinueHeader,
        Self::ContinueMeta,
        Self::LayoutSingle,
        Self::LayoutSpread,
        Self::LayoutWebtoon,
        Self::FitHeight,
        Self::FitWidth,
        Self::FitOriginal,
        Self::FitHeightShort,
        Self::FitWidthShort,
        Self::DirectionLtr,
        Self::DirectionRtl,
        Self::Library,
        Self::BackToLibraryHelp,
        Self::Fit,
        Self::Direction,
        Self::CoverOffset,
        Self::CoverOffsetHelp,
        Self::Zoom,
        Self::Mode,
        Self::Page,
        Self::ChapterPickerHelp,
        Self::FitModeHelp,
        Self::ZoomInHelp,
        Self::ZoomOutHelp,
        Self::ResetZoomHelp,
        Self::GoToPageHelp,
        Self::PreviousChapterHelp,
        Self::NextChapterHelp,
        Self::PreviousPageLeftHelp,
        Self::NextPageLeftHelp,
        Self::PreviousPageRightHelp,
        Self::NextPageRightHelp,
        Self::ControlsHelp,
        Self::FullScreenHelp,
        Self::LoadingChapter,
        Self::ChapterPickerTitle,
        Self::ChapterPickerSearch,
        Self::ChapterPickerEmpty,
        Self::ChapterPickerFooter,
        Self::PageEntryHint,
        Self::OpenPageFailed,
        Self::ToastLastChapter,
        Self::ToastFirstChapter,
        Self::ToastNextUp,
        Self::ToastInvalidPage,
        Self::ExitFullScreenHelp,
        Self::ShowSidebarHelp,
        Self::HideSidebarHelp,
        Self::HelpTitle,
        Self::HelpSubtitle,
        Self::HelpClose,
        Self::HelpKeyboard,
        Self::HelpMouse,
        Self::HelpFooter,
        Self::HelpPageBackForward,
        Self::HelpPageReadingOrder,
        Self::HelpScreenForward,
        Self::HelpScreenBackward,
        Self::HelpScrollWebtoon,
        Self::HelpFirstLastPage,
        Self::HelpChapterBackForward,
        Self::HelpChapterList,
        Self::HelpCoverOffset,
        Self::HelpLayoutModes,
        Self::HelpDirection,
        Self::HelpFitModes,
        Self::HelpZoom,
        Self::HelpGoToPage,
        Self::HelpFullScreen,
        Self::HelpThisSheet,
        Self::HelpToLibrary,
        Self::HelpClickSides,
        Self::HelpDoubleClickCenter,
        Self::HelpSmartZoom,
        Self::HelpWheel,
        Self::HelpWheelAction,
        Self::HelpCommandWheel,
        Self::HelpZoomToCursor,
        Self::HelpDrag,
        Self::HelpDragAction,
        Self::HelpSideButtons,
        Self::HelpRightClick,
        Self::HelpCommandMenu,
        Self::HelpPinch,
        Self::HelpPinchAction,
        Self::HelpTwoFingerSwipe,
        Self::HelpTwoFingerSwipeAction,
        Self::HelpLeftEdge,
        Self::HelpLeftEdgeAction,
        Self::ScanUnreadable,
        Self::ScanNotDirectory,
        Self::DecodeCannotOpen,
        Self::DecodeCannotDecode,
        Self::DecodeCannotReadSize,
        Self::DecodeInvalidImage,
        Self::ArchiveUnreadable,
        Self::ArchiveUnsupported,
        Self::ArchiveEncrypted,
        Self::ArchiveEntryMissing,
        Self::ArchiveTooLarge,
        Self::ArchiveToolUnavailable,
        Self::PdfUnreadable,
        Self::RangeEmpty,
        Self::RangeLabel,
        Self::AddCollectionsTitle,
        Self::AddCollectionsMessage,
        Self::AddCollectionsPrompt,
        Self::AlreadyAdded,
        Self::CollectionUnavailable,
        Self::MissingProjectPath,
        Self::CountPageOne,
        Self::CountPageFew,
        Self::CountPageMany,
        Self::CountPageOther,
        Self::CountChapterOne,
        Self::CountChapterFew,
        Self::CountChapterMany,
        Self::CountChapterOther,
        Self::CountMangaOne,
        Self::CountMangaFew,
        Self::CountMangaMany,
        Self::CountMangaOther,
        Self::CountCollectionOne,
        Self::CountCollectionFew,
        Self::CountCollectionMany,
        Self::CountCollectionOther,
        Self::CompactPage,
        Self::CompactChapter,
    ];

    pub fn text(self, lang: AppLanguage) -> &'static str {
        match lang {
            AppLanguage::English => self.english(),
            AppLanguage::Russian => self.russian(),
        }
    }

    pub fn english(self) -> &'static str {
        match self {
            Self::Ok => "OK",
            Self::ErrorTitle => "Error",
            Self::Refresh => "Refresh",
            Self::CheckAgain => "Check Again",
            Self::RevealInFinder => {
                if cfg!(target_os = "macos") {
                    "Show in Finder"
                } else if cfg!(target_os = "windows") {
                    "Show in Explorer"
                } else {
                    "Show in File Manager"
                }
            }
            Self::RemoveFromApp => "Remove from App",
            Self::AddCollection => "Add Collection",
            Self::RefreshCollection => "Refresh Collection",
            Self::DefaultCollectionName => "Collection",
            Self::FolderUnavailable => "Folder unavailable",
            Self::PreviousPage => "Previous Page",
            Self::NextPage => "Next Page",
            Self::PreviousChapter => "Previous Chapter",
            Self::NextChapter => "Next Chapter",
            Self::GoToPage => "Go to Page…",
            Self::CloseWindow => "Close Window",
            Self::MinimizeWindow => "Minimize",
            Self::FullScreen => "Full Screen",
            Self::ZoomIn => "Zoom In",
            Self::ZoomOut => "Zoom Out",
            Self::ResetZoom => "Reset Zoom",
            Self::BackToLibrary => "Back to Library",
            Self::OpenControls => "Controls…",
            Self::MenuAbout => "About Komafold",
            Self::MenuHide => "Hide Komafold",
            Self::MenuHideOthers => "Hide Others",
            Self::MenuShowAll => "Show All",
            Self::MenuQuit => "Quit Komafold",
            Self::MenuFile => "File",
            Self::MenuAddCollection => "Add Collection…",
            Self::MenuCloseReader => "Close Reader",
            Self::MenuEdit => "Edit",
            Self::MenuFind => "Find…",
            Self::MenuUndo => "Undo",
            Self::MenuRedo => "Redo",
            Self::MenuCut => "Cut",
            Self::MenuCopy => "Copy",
            Self::MenuPaste => "Paste",
            Self::MenuSelectAll => "Select All",
            Self::MenuReading => "Reading",
            Self::MenuView => "View",
            Self::MenuToggleSidebar => "Show/Hide Sidebar",
            Self::MenuActualSize => "Actual Size",
            Self::MenuWindow => "Window",
            Self::MenuWindowZoom => "Zoom",
            Self::MenuHelp => "Help",
            Self::MenuReaderControls => "Reader Controls",
            Self::WelcomeTagline => {
                if cfg!(target_os = "macos") {
                    "A quiet, fast manga reader for macOS"
                } else if cfg!(target_os = "windows") {
                    "A quiet, fast manga reader for Windows"
                } else {
                    "A quiet, fast manga reader for Linux"
                }
            }
            Self::WelcomeDescription => {
                "Add one or more collection folders — the app will keep them open at the same time."
            }
            Self::WelcomeHowItWorks => "How It Works",
            Self::WelcomeFooter => {
                if cfg!(target_os = "macos") {
                    "Native Rune · Metal GPU"
                } else {
                    "Native Rune · GPU"
                }
            }
            Self::StructureCollection => "Collection",
            Self::StructureAnyFolder => "any folder",
            Self::StructureManga => "Manga",
            Self::StructureNamedFolder => "folder with a name",
            Self::StructureChapter => "Chapter",
            Self::StructureImagesOrSubfolders => "images or subfolders",
            Self::CollectionsHeader => "COLLECTIONS",
            Self::CollectionHeader => "COLLECTION",
            Self::SearchPlaceholder => "Search collection",
            Self::AddCollectionHelp => {
                if cfg!(target_os = "macos") {
                    "Add Collection (⌘O)"
                } else {
                    "Add Collection (Ctrl+O)"
                }
            }
            Self::RefreshCollectionHelp => {
                if cfg!(target_os = "macos") {
                    "Refresh Collection (⌘R)"
                } else {
                    "Refresh Collection (Ctrl+R)"
                }
            }
            Self::CollectionActions => "Collection Actions",
            Self::ScanningCollection => "Scanning collection…",
            Self::SelectCollection => "Select a Collection",
            Self::SortByHelp => "Sort Library",
            Self::SortName => "Name",
            Self::SortRecent => "Recently Read",
            Self::SortChapters => "Chapter Count",
            Self::SortPages => "Page Count",
            Self::SortProgress => "Reading Progress",
            Self::SortDateAdded => "Date Added",
            Self::SortDateModified => "Date Modified",
            Self::SortAscending => "Ascending",
            Self::SortDescending => "Descending",
            Self::NothingFound => "Nothing Found",
            Self::TryAnotherQuery => "Try a different query or filter.",
            Self::ResetFilters => "Reset Filters",
            Self::ShowingRange => "Showing {}",
            Self::SearchQuote => "“{}”",
            Self::EmptyNoManga => "No Manga in This Collection",
            Self::EmptyAddFolders => {
                "Add manga folders to this collection — they will appear here automatically."
            }
            Self::UnavailableCollectionTitle => "Collection Folder Is Unavailable",
            Self::Checking => "Checking…",
            Self::FilterAll => "All",
            Self::FilterReading => "Reading",
            Self::FilterCompleted => "Completed",
            Self::StatusUnread => "NEW",
            Self::StatusReading => "READING",
            Self::StatusCompleted => "COMPLETED",
            Self::Read => "Read",
            Self::ContinueAction => "Continue",
            Self::Restart => "Start Over",
            Self::ChaptersMenu => "Chapters",
            Self::ChapterRange => "Chapters {}–{}",
            Self::MarkUnread => "Mark as Unread",
            Self::MarkRead => "Mark as Read",
            Self::ContinueHeader => "CONTINUE READING",
            Self::ContinueMeta => "{} · p. {} of {}",
            Self::LayoutSingle => "Single Page",
            Self::LayoutSpread => "Spread",
            Self::LayoutWebtoon => "Webtoon",
            Self::FitHeight => "Fit Height",
            Self::FitWidth => "Fit Width",
            Self::FitOriginal => "Actual Size",
            Self::FitHeightShort => "Height",
            Self::FitWidthShort => "Width",
            Self::DirectionLtr => "Left to Right",
            Self::DirectionRtl => "Right to Left",
            Self::Library => "Library",
            Self::BackToLibraryHelp => "Back to Library (Esc)",
            Self::Fit => "Fit",
            Self::Direction => "Direction",
            Self::CoverOffset => "Cover",
            Self::CoverOffsetHelp => "Keep the first page alone so two-page spreads line up (C)",
            Self::Zoom => "Zoom",
            Self::Mode => "Mode",
            Self::Page => "Page",
            Self::ChapterPickerHelp => "Choose Chapter (L)",
            Self::FitModeHelp => "Fit mode (H / W / O)",
            Self::ZoomInHelp => {
                if cfg!(target_os = "macos") {
                    "Zoom In (⌘+)"
                } else {
                    "Zoom In (Ctrl++)"
                }
            }
            Self::ZoomOutHelp => {
                if cfg!(target_os = "macos") {
                    "Zoom Out (⌘−)"
                } else {
                    "Zoom Out (Ctrl+-)"
                }
            }
            Self::ResetZoomHelp => {
                if cfg!(target_os = "macos") {
                    "Reset Zoom (0 or ⌘0)"
                } else {
                    "Reset Zoom (0 or Ctrl+0)"
                }
            }
            Self::GoToPageHelp => "Go to Page (G)",
            Self::PreviousChapterHelp => {
                if cfg!(target_os = "macos") {
                    "Previous Chapter (⌘← or [)"
                } else {
                    "Previous Chapter (Ctrl+← or [)"
                }
            }
            Self::NextChapterHelp => {
                if cfg!(target_os = "macos") {
                    "Next Chapter (⌘→ or ])"
                } else {
                    "Next Chapter (Ctrl+→ or ])"
                }
            }
            Self::PreviousPageLeftHelp => "Previous Page (←)",
            Self::NextPageLeftHelp => "Next Page (←)",
            Self::PreviousPageRightHelp => "Previous Page (→)",
            Self::NextPageRightHelp => "Next Page (→)",
            Self::ControlsHelp => "Controls & Shortcuts (?)",
            Self::FullScreenHelp => "Full Screen (F)",
            Self::LoadingChapter => "Loading chapter",
            Self::ChapterPickerTitle => "Chapters",
            Self::ChapterPickerSearch => "Search chapters",
            Self::ChapterPickerEmpty => "No chapters found",
            Self::ChapterPickerFooter => "Esc — close · Return — open first match",
            Self::PageEntryHint => "Enter — go · Esc — cancel",
            Self::OpenPageFailed => "Couldn't open page\n{}",
            Self::ToastLastChapter => "This is the last chapter in the collection",
            Self::ToastFirstChapter => "This is the first chapter in the collection",
            Self::ToastNextUp => "Next: {}",
            Self::ToastInvalidPage => "Enter a page from 1 to {}",
            Self::ExitFullScreenHelp => "Exit Full Screen (F)",
            Self::ShowSidebarHelp => {
                if cfg!(target_os = "macos") {
                    "Show Sidebar (⌘\\)"
                } else {
                    "Show Sidebar (Ctrl+\\)"
                }
            }
            Self::HideSidebarHelp => {
                if cfg!(target_os = "macos") {
                    "Hide Sidebar (⌘\\)"
                } else {
                    "Hide Sidebar (Ctrl+\\)"
                }
            }
            Self::HelpTitle => "Controls",
            Self::HelpSubtitle => "cheat sheet",
            Self::HelpClose => "Close (Esc)",
            Self::HelpKeyboard => "KEYBOARD",
            Self::HelpMouse => "MOUSE & TRACKPAD",
            Self::HelpFooter => {
                "In RTL, arrows and click zones are mirrored. Keys are read by physical position, so the layout doesn't matter."
            }
            Self::HelpPageBackForward => "Page back / forward",
            Self::HelpPageReadingOrder => "Same in reading order",
            Self::HelpScreenForward => "Screen or page forward",
            Self::HelpScreenBackward => "Screen or page back",
            Self::HelpScrollWebtoon => "Scroll (webtoon) / page",
            Self::HelpFirstLastPage => "First / last page",
            Self::HelpChapterBackForward => "Chapter back / forward",
            Self::HelpChapterList => "Chapter list",
            Self::HelpCoverOffset => "Cover page offset (spread)",
            Self::HelpLayoutModes => "Page / spread / webtoon",
            Self::HelpDirection => "Direction RTL ↔ LTR",
            Self::HelpFitModes => "Fit height / width / 1:1",
            Self::HelpZoom => "Zoom / reset to 100%",
            Self::HelpGoToPage => "Go to page",
            Self::HelpFullScreen => "Full screen",
            Self::HelpThisSheet => "This cheat sheet",
            Self::HelpToLibrary => "Back to library",
            Self::HelpClickSides => "Click left / right",
            Self::HelpDoubleClickCenter => "Double-click in the center",
            Self::HelpSmartZoom => "2.5× and back",
            Self::HelpWheel => "Wheel",
            Self::HelpWheelAction => "Page if everything fits; otherwise scroll",
            Self::HelpCommandWheel => {
                if cfg!(target_os = "macos") {
                    "⌘ + wheel"
                } else {
                    "Ctrl + wheel"
                }
            }
            Self::HelpZoomToCursor => "Zoom to cursor",
            Self::HelpDrag => "Dragging",
            Self::HelpDragAction => "Pan when zoomed or on a long page",
            Self::HelpSideButtons => "Side buttons",
            Self::HelpRightClick => "Right-click",
            Self::HelpCommandMenu => "Command menu",
            Self::HelpPinch => "Pinch",
            Self::HelpPinchAction => "Zoom; two fingers pan when zoomed",
            Self::HelpTwoFingerSwipe => "Two-finger swipe",
            Self::HelpTwoFingerSwipeAction => "Horizontal turns the page; pans when zoomed",
            Self::HelpLeftEdge => "Left edge",
            Self::HelpLeftEdgeAction => "Full-height panel: modes, pages, slider",
            Self::ScanUnreadable => "Couldn't read folder {}",
            Self::ScanNotDirectory => "{} is not a folder",
            Self::DecodeCannotOpen => "Couldn't open {}",
            Self::DecodeCannotDecode => "Couldn't decode {}",
            Self::DecodeCannotReadSize => "Couldn't read the size of {}",
            Self::DecodeInvalidImage => "Couldn't decode the image",
            Self::ArchiveUnreadable => "Couldn't read the archive",
            Self::ArchiveUnsupported => "This archive format isn't supported",
            Self::ArchiveEncrypted => "The archive is password protected",
            Self::ArchiveEntryMissing => "Couldn't find {} in the archive",
            Self::ArchiveTooLarge => "The file inside the archive is too large",
            Self::ArchiveToolUnavailable => "The system archive tool is unavailable",
            Self::PdfUnreadable => "Couldn't read the PDF",
            Self::RangeEmpty => "0 of 0",
            Self::RangeLabel => "{}–{} of {}",
            Self::AddCollectionsTitle => "Add Collections",
            Self::AddCollectionsMessage => "Choose one or more folders with manga or chapters.",
            Self::AddCollectionsPrompt => "Add",
            Self::AlreadyAdded => "These collections are already added.",
            Self::CollectionUnavailable => "Collection folder is unavailable: {}",
            Self::MissingProjectPath => "The --project option needs a folder path.",
            Self::CountPageOne => "page",
            Self::CountPageFew => "pages",
            Self::CountPageMany => "pages",
            Self::CountPageOther => "pages",
            Self::CountChapterOne => "chapter",
            Self::CountChapterFew => "chapters",
            Self::CountChapterMany => "chapters",
            Self::CountChapterOther => "chapters",
            Self::CountMangaOne => "manga",
            Self::CountMangaFew => "manga",
            Self::CountMangaMany => "manga",
            Self::CountMangaOther => "manga",
            Self::CountCollectionOne => "collection",
            Self::CountCollectionFew => "collections",
            Self::CountCollectionMany => "collections",
            Self::CountCollectionOther => "collections",
            Self::CompactPage => "p.",
            Self::CompactChapter => "ch.",
        }
    }

    pub fn russian(self) -> &'static str {
        match self {
            Self::Ok => "Хорошо",
            Self::ErrorTitle => "Ошибка",
            Self::Refresh => "Обновить",
            Self::CheckAgain => "Проверить снова",
            Self::RevealInFinder => {
                if cfg!(target_os = "macos") {
                    "Показать в Finder"
                } else if cfg!(target_os = "windows") {
                    "Показать в Проводнике"
                } else {
                    "Показать в файловом менеджере"
                }
            }
            Self::RemoveFromApp => "Убрать из приложения",
            Self::AddCollection => "Добавить коллекцию",
            Self::RefreshCollection => "Обновить коллекцию",
            Self::DefaultCollectionName => "Коллекция",
            Self::FolderUnavailable => "Папка недоступна",
            Self::PreviousPage => "Предыдущая страница",
            Self::NextPage => "Следующая страница",
            Self::PreviousChapter => "Предыдущая глава",
            Self::NextChapter => "Следующая глава",
            Self::GoToPage => "Перейти к странице…",
            Self::CloseWindow => "Закрыть окно",
            Self::MinimizeWindow => "Свернуть",
            Self::FullScreen => "Полный экран",
            Self::ZoomIn => "Увеличить",
            Self::ZoomOut => "Уменьшить",
            Self::ResetZoom => "Сбросить масштаб",
            Self::BackToLibrary => "В библиотеку",
            Self::OpenControls => "Управление…",
            Self::MenuAbout => "О Komafold",
            Self::MenuHide => "Скрыть Komafold",
            Self::MenuHideOthers => "Скрыть остальные",
            Self::MenuShowAll => "Показать все",
            Self::MenuQuit => "Завершить Komafold",
            Self::MenuFile => "Файл",
            Self::MenuAddCollection => "Добавить коллекцию…",
            Self::MenuCloseReader => "Закрыть читалку",
            Self::MenuEdit => "Правка",
            Self::MenuFind => "Найти…",
            Self::MenuUndo => "Отменить",
            Self::MenuRedo => "Повторить",
            Self::MenuCut => "Вырезать",
            Self::MenuCopy => "Копировать",
            Self::MenuPaste => "Вставить",
            Self::MenuSelectAll => "Выбрать всё",
            Self::MenuReading => "Чтение",
            Self::MenuView => "Вид",
            Self::MenuToggleSidebar => "Показать/скрыть панель",
            Self::MenuActualSize => "Фактический размер",
            Self::MenuWindow => "Окно",
            Self::MenuWindowZoom => "Масштаб",
            Self::MenuHelp => "Справка",
            Self::MenuReaderControls => "Управление читалкой",
            Self::WelcomeTagline => {
                if cfg!(target_os = "macos") {
                    "Тихая, быстрая читалка манги для macOS"
                } else if cfg!(target_os = "windows") {
                    "Тихая, быстрая читалка манги для Windows"
                } else {
                    "Тихая, быстрая читалка манги для Linux"
                }
            }
            Self::WelcomeDescription => {
                "Добавьте одну или несколько папок-коллекций — приложение будет держать их открытыми одновременно."
            }
            Self::WelcomeHowItWorks => "Как это работает",
            Self::WelcomeFooter => {
                if cfg!(target_os = "macos") {
                    "Нативный Rune · Metal GPU"
                } else {
                    "Нативный Rune · GPU"
                }
            }
            Self::StructureCollection => "Коллекция",
            Self::StructureAnyFolder => "любая папка",
            Self::StructureManga => "Манга",
            Self::StructureNamedFolder => "папка с названием",
            Self::StructureChapter => "Глава",
            Self::StructureImagesOrSubfolders => "картинки или подпапки",
            Self::CollectionsHeader => "КОЛЛЕКЦИИ",
            Self::CollectionHeader => "КОЛЛЕКЦИЯ",
            Self::SearchPlaceholder => "Поиск в коллекции",
            Self::AddCollectionHelp => {
                if cfg!(target_os = "macos") {
                    "Добавить коллекцию (⌘O)"
                } else {
                    "Добавить коллекцию (Ctrl+O)"
                }
            }
            Self::RefreshCollectionHelp => {
                if cfg!(target_os = "macos") {
                    "Обновить коллекцию (⌘R)"
                } else {
                    "Обновить коллекцию (Ctrl+R)"
                }
            }
            Self::CollectionActions => "Действия с коллекцией",
            Self::ScanningCollection => "Сканирую коллекцию…",
            Self::SelectCollection => "Выберите коллекцию",
            Self::SortByHelp => "Сортировка библиотеки",
            Self::SortName => "По имени",
            Self::SortRecent => "Недавно читанные",
            Self::SortChapters => "По числу глав",
            Self::SortPages => "По числу страниц",
            Self::SortProgress => "По прогрессу",
            Self::SortDateAdded => "По дате добавления",
            Self::SortDateModified => "По дате изменения",
            Self::SortAscending => "По возрастанию",
            Self::SortDescending => "По убыванию",
            Self::NothingFound => "Ничего не найдено",
            Self::TryAnotherQuery => "Попробуйте изменить запрос или фильтр.",
            Self::ResetFilters => "Сбросить фильтры",
            Self::ShowingRange => "Показано {}",
            Self::SearchQuote => "«{}»",
            Self::EmptyNoManga => "В коллекции нет манги",
            Self::EmptyAddFolders => {
                "Добавьте папки с мангой в эту коллекцию — они появятся здесь автоматически."
            }
            Self::UnavailableCollectionTitle => "Папка коллекции недоступна",
            Self::Checking => "Проверяю…",
            Self::FilterAll => "Все",
            Self::FilterReading => "Читаю",
            Self::FilterCompleted => "Прочитано",
            Self::StatusUnread => "НОВОЕ",
            Self::StatusReading => "ЧИТАЮ",
            Self::StatusCompleted => "ПРОЧИТАНО",
            Self::Read => "Читать",
            Self::ContinueAction => "Продолжить",
            Self::Restart => "Начать сначала",
            Self::ChaptersMenu => "Главы",
            Self::ChapterRange => "Главы {}–{}",
            Self::MarkUnread => "Отметить непрочитанным",
            Self::MarkRead => "Отметить прочитанным",
            Self::ContinueHeader => "ПРОДОЛЖИТЬ ЧТЕНИЕ",
            Self::ContinueMeta => "{} · стр. {} из {}",
            Self::LayoutSingle => "Одна страница",
            Self::LayoutSpread => "Разворот",
            Self::LayoutWebtoon => "Webtoon",
            Self::FitHeight => "По высоте окна",
            Self::FitWidth => "По ширине окна",
            Self::FitOriginal => "Оригинальный размер",
            Self::FitHeightShort => "Высота",
            Self::FitWidthShort => "Ширина",
            Self::DirectionLtr => "Слева направо",
            Self::DirectionRtl => "Справа налево",
            Self::Library => "Библиотека",
            Self::BackToLibraryHelp => "Вернуться в библиотеку (Esc)",
            Self::Fit => "Вписать",
            Self::Direction => "Направление",
            Self::CoverOffset => "Обложка",
            Self::CoverOffsetHelp => {
                "Показывать первую страницу отдельно, чтобы развороты совпадали (C)"
            }
            Self::Zoom => "Масштаб",
            Self::Mode => "Режим",
            Self::Page => "Страница",
            Self::ChapterPickerHelp => "Выбрать главу (L)",
            Self::FitModeHelp => "Режим вписывания (H / W / O)",
            Self::ZoomInHelp => {
                if cfg!(target_os = "macos") {
                    "Увеличить (⌘+)"
                } else {
                    "Увеличить (Ctrl++)"
                }
            }
            Self::ZoomOutHelp => {
                if cfg!(target_os = "macos") {
                    "Уменьшить (⌘−)"
                } else {
                    "Уменьшить (Ctrl+-)"
                }
            }
            Self::ResetZoomHelp => {
                if cfg!(target_os = "macos") {
                    "Сбросить масштаб (0 или ⌘0)"
                } else {
                    "Сбросить масштаб (0 или Ctrl+0)"
                }
            }
            Self::GoToPageHelp => "Перейти к странице (G)",
            Self::PreviousChapterHelp => {
                if cfg!(target_os = "macos") {
                    "Предыдущая глава (⌘← или [)"
                } else {
                    "Предыдущая глава (Ctrl+← или [)"
                }
            }
            Self::NextChapterHelp => {
                if cfg!(target_os = "macos") {
                    "Следующая глава (⌘→ или ])"
                } else {
                    "Следующая глава (Ctrl+→ или ])"
                }
            }
            Self::PreviousPageLeftHelp => "Предыдущая страница (←)",
            Self::NextPageLeftHelp => "Следующая страница (←)",
            Self::PreviousPageRightHelp => "Предыдущая страница (→)",
            Self::NextPageRightHelp => "Следующая страница (→)",
            Self::ControlsHelp => "Управление и горячие клавиши (?)",
            Self::FullScreenHelp => "Полный экран (F)",
            Self::LoadingChapter => "Загрузка главы",
            Self::ChapterPickerTitle => "Главы",
            Self::ChapterPickerSearch => "Поиск глав",
            Self::ChapterPickerEmpty => "Главы не найдены",
            Self::ChapterPickerFooter => "Esc — закрыть · Return — открыть первое совпадение",
            Self::PageEntryHint => "Enter — перейти · Esc — отмена",
            Self::OpenPageFailed => "Не удалось открыть страницу\n{}",
            Self::ToastLastChapter => "Это последняя глава в коллекции",
            Self::ToastFirstChapter => "Это первая глава в коллекции",
            Self::ToastNextUp => "Дальше: {}",
            Self::ToastInvalidPage => "Введите страницу от 1 до {}",
            Self::ExitFullScreenHelp => "Выйти из полного экрана (F)",
            Self::ShowSidebarHelp => {
                if cfg!(target_os = "macos") {
                    "Показать панель (⌘\\)"
                } else {
                    "Показать панель (Ctrl+\\)"
                }
            }
            Self::HideSidebarHelp => {
                if cfg!(target_os = "macos") {
                    "Скрыть панель (⌘\\)"
                } else {
                    "Скрыть панель (Ctrl+\\)"
                }
            }
            Self::HelpTitle => "Управление",
            Self::HelpSubtitle => "шпаргалка",
            Self::HelpClose => "Закрыть (Esc)",
            Self::HelpKeyboard => "КЛАВИАТУРА",
            Self::HelpMouse => "МЫШЬ И ТРЕКПАД",
            Self::HelpFooter => {
                "В RTL стрелки и клик-зоны зеркальны. Нажатия читаются по физическим клавишам, поэтому раскладка не важна."
            }
            Self::HelpPageBackForward => "Страница назад / вперёд",
            Self::HelpPageReadingOrder => "То же в порядке чтения",
            Self::HelpScreenForward => "Экран или страница вперёд",
            Self::HelpScreenBackward => "Экран или страница назад",
            Self::HelpScrollWebtoon => "Прокрутка (webtoon) / страница",
            Self::HelpFirstLastPage => "Первая / последняя страница",
            Self::HelpChapterBackForward => "Глава назад / вперёд",
            Self::HelpChapterList => "Список глав",
            Self::HelpCoverOffset => "Обложка отдельно (разворот)",
            Self::HelpLayoutModes => "Страница / разворот / webtoon",
            Self::HelpDirection => "Направление RTL ↔ LTR",
            Self::HelpFitModes => "Вписать по высоте / ширине / 1:1",
            Self::HelpZoom => "Зум / сброс к 100%",
            Self::HelpGoToPage => "Перейти к странице",
            Self::HelpFullScreen => "Полный экран",
            Self::HelpThisSheet => "Эта шпаргалка",
            Self::HelpToLibrary => "В библиотеку",
            Self::HelpClickSides => "Клик слева / справа",
            Self::HelpDoubleClickCenter => "Двойной клик в центре",
            Self::HelpSmartZoom => "2.5× и обратно",
            Self::HelpWheel => "Колесо",
            Self::HelpWheelAction => "Страница, если всё помещается; иначе прокрутка",
            Self::HelpCommandWheel => {
                if cfg!(target_os = "macos") {
                    "⌘ + колесо"
                } else {
                    "Ctrl + колесо"
                }
            }
            Self::HelpZoomToCursor => "Зум к курсору",
            Self::HelpDrag => "Перетаскивание",
            Self::HelpDragAction => "Панорама при зуме и длинной странице",
            Self::HelpSideButtons => "Боковые кнопки",
            Self::HelpRightClick => "Правый клик",
            Self::HelpCommandMenu => "Меню команд",
            Self::HelpPinch => "Пинч",
            Self::HelpPinchAction => "Зум; два пальца при зуме — панорама",
            Self::HelpTwoFingerSwipe => "Свайп двумя пальцами",
            Self::HelpTwoFingerSwipeAction => "Горизонтально — страница; при зуме — панорама",
            Self::HelpLeftEdge => "Левый край",
            Self::HelpLeftEdgeAction => "Панель на всю высоту: режимы, страницы, слайдер",
            Self::ScanUnreadable => "Не удалось прочитать папку {}",
            Self::ScanNotDirectory => "{} не является папкой",
            Self::DecodeCannotOpen => "Не удалось открыть {}",
            Self::DecodeCannotDecode => "Не удалось декодировать {}",
            Self::DecodeCannotReadSize => "Не удалось прочитать размер {}",
            Self::DecodeInvalidImage => "Не удалось декодировать изображение",
            Self::ArchiveUnreadable => "Не удалось прочитать архив",
            Self::ArchiveUnsupported => "Этот формат архива не поддерживается",
            Self::ArchiveEncrypted => "Архив защищён паролем",
            Self::ArchiveEntryMissing => "Не удалось найти {} в архиве",
            Self::ArchiveTooLarge => "Слишком большой файл внутри архива",
            Self::ArchiveToolUnavailable => "Системная утилита для архивов недоступна",
            Self::PdfUnreadable => "Не удалось прочитать PDF",
            Self::RangeEmpty => "0 из 0",
            Self::RangeLabel => "{}–{} из {}",
            Self::AddCollectionsTitle => "Добавить коллекции",
            Self::AddCollectionsMessage => {
                "Выберите одну или несколько папок с мангой или главами."
            }
            Self::AddCollectionsPrompt => "Добавить",
            Self::AlreadyAdded => "Эти коллекции уже добавлены.",
            Self::CollectionUnavailable => "Папка коллекции недоступна: {}",
            Self::MissingProjectPath => "Для параметра --project нужен путь к папке.",
            Self::CountPageOne => "страница",
            Self::CountPageFew => "страницы",
            Self::CountPageMany => "страниц",
            Self::CountPageOther => "страниц",
            Self::CountChapterOne => "глава",
            Self::CountChapterFew => "главы",
            Self::CountChapterMany => "глав",
            Self::CountChapterOther => "глав",
            Self::CountMangaOne => "манга",
            Self::CountMangaFew => "манги",
            Self::CountMangaMany => "манг",
            Self::CountMangaOther => "манг",
            Self::CountCollectionOne => "коллекция",
            Self::CountCollectionFew => "коллекции",
            Self::CountCollectionMany => "коллекций",
            Self::CountCollectionOther => "коллекций",
            Self::CompactPage => "стр.",
            Self::CompactChapter => "гл.",
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Localization {
    pub language: AppLanguage,
}

#[allow(dead_code)]
impl Localization {
    pub fn current() -> Self {
        static CURRENT: OnceLock<Localization> = OnceLock::new();
        *CURRENT.get_or_init(|| Localization {
            language: AppLanguage::system(),
        })
    }

    pub fn with_language(language: AppLanguage) -> Self {
        Self { language }
    }

    pub fn text(self, key: LocKey) -> &'static str {
        key.text(self.language)
    }

    pub fn counted(self, count: usize, noun: CountedNoun, compact: bool) -> String {
        if compact && let Some(key) = noun.compact_key() {
            return format!("{count} {}", self.text(key));
        }
        let category = self.language.plural_category(count as isize);
        format!("{count} {}", self.text(noun.key(category)))
    }
}

pub fn t(key: LocKey) -> &'static str {
    Localization::current().text(key)
}

pub fn tf1(key: LocKey, arg: impl std::fmt::Display) -> String {
    t(key).replacen("{}", &arg.to_string(), 1)
}

pub fn tf2(key: LocKey, a: impl std::fmt::Display, b: impl std::fmt::Display) -> String {
    t(key)
        .replacen("{}", &a.to_string(), 1)
        .replacen("{}", &b.to_string(), 1)
}

#[allow(dead_code)]
pub fn tf3(
    key: LocKey,
    a: impl std::fmt::Display,
    b: impl std::fmt::Display,
    c: impl std::fmt::Display,
) -> String {
    t(key)
        .replacen("{}", &a.to_string(), 1)
        .replacen("{}", &b.to_string(), 1)
        .replacen("{}", &c.to_string(), 1)
}

#[allow(dead_code)]
pub fn format_pages(count: usize) -> String {
    Localization::current().counted(count, CountedNoun::Page, false)
}

#[allow(dead_code)]
pub fn format_chapters(count: usize) -> String {
    Localization::current().counted(count, CountedNoun::Chapter, false)
}

#[allow(dead_code)]
pub fn format_mangas(count: usize) -> String {
    Localization::current().counted(count, CountedNoun::Manga, false)
}

#[allow(dead_code)]
pub fn format_collections(count: usize) -> String {
    Localization::current().counted(count, CountedNoun::Collection, false)
}

#[allow(dead_code)]
pub fn format_pages_compact(count: usize) -> String {
    Localization::current().counted(count, CountedNoun::Page, true)
}

#[allow(dead_code)]
pub fn format_chapters_compact(count: usize) -> String {
    Localization::current().counted(count, CountedNoun::Chapter, true)
}

#[allow(dead_code)]
pub fn format_percent(value: f64) -> String {
    format!("{}%", (value * 100.0).round() as i32)
}
