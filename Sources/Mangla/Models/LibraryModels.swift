import CoreGraphics
import Foundation

// MARK: - Filesystem entities

/// A single page of a chapter.
struct PageItem: Identifiable, Hashable, Sendable {
    let source: PageSource

    init(source: PageSource) {
        self.source = source
    }

    /// Convenience for folder pages.
    init(url: URL) {
        self.source = .imageFile(url)
    }

    var id: PageSource { source }

    /// Page name without its extension, used by tests and diagnostics.
    var name: String {
        switch source {
        case .imageFile(let url):
            return url.deletingPathExtension().lastPathComponent
        case .archiveEntry(_, let entry):
            let file = (entry as NSString).lastPathComponent
            return (file as NSString).deletingPathExtension
        case .pdfPage(_, let index):
            return "\(index + 1)"
        }
    }

    var fileExtension: String {
        switch source {
        case .imageFile(let url):
            return url.pathExtension.lowercased()
        case .archiveEntry(_, let entry):
            return (entry as NSString).pathExtension.lowercased()
        case .pdfPage:
            return "pdf"
        }
    }
}

/// A page ready to be rendered. `pixelSize` always holds the *upright* size
/// (EXIF orientation already applied).
struct PageSlot: Identifiable, Hashable, Sendable {
    let source: PageSource
    let pixelSize: CGSize

    init(source: PageSource, pixelSize: CGSize) {
        self.source = source
        self.pixelSize = pixelSize
    }

    /// Convenience for folder pages.
    init(url: URL, pixelSize: CGSize) {
        self.init(source: .imageFile(url), pixelSize: pixelSize)
    }

    var id: PageSource { source }
    var aspectRatio: CGFloat {
        guard pixelSize.height > 0 else { return 0.68 }
        return pixelSize.width / pixelSize.height
    }
    var isWide: Bool { pixelSize.width > pixelSize.height * 1.02 }
}

struct ChapterItem: Identifiable, Hashable, Sendable {
    let id: String
    let title: String
    /// Folder or archive/PDF file that owns the chapter.
    let containerURL: URL
    let pages: [PageItem]

    var pageCount: Int { pages.count }
    var firstPageSource: PageSource? { pages.first?.source }

    static func == (lhs: ChapterItem, rhs: ChapterItem) -> Bool { lhs.id == rhs.id }
    func hash(into hasher: inout Hasher) { hasher.combine(id) }
}

struct MangaItem: Identifiable, Hashable, Sendable {
    let id: String
    let title: String
    /// Folder, or the archive/PDF file when a single file is its own manga.
    let containerURL: URL
    let chapters: [ChapterItem]
    /// Filesystem creation date of the container, with the modification date
    /// as a fallback. Used by the "Date Added" library sort.
    let addedAt: Date?
    /// Latest filesystem modification date across the container and its chapters.
    /// Used by the "Date Modified" library sort.
    let modifiedAt: Date?

    init(
        id: String,
        title: String,
        containerURL: URL,
        chapters: [ChapterItem],
        addedAt: Date? = nil,
        modifiedAt: Date? = nil
    ) {
        self.id = id
        self.title = title
        self.containerURL = containerURL
        self.chapters = chapters
        self.addedAt = addedAt
        self.modifiedAt = modifiedAt
    }

    var chapterCount: Int { chapters.count }
    var pageCount: Int { chapters.reduce(0) { $0 + $1.pageCount } }
    var coverSource: PageSource? { chapters.first?.firstPageSource }

    func hasSameContent(as other: MangaItem) -> Bool {
        guard id == other.id,
            title == other.title,
            containerURL == other.containerURL,
            addedAt == other.addedAt,
            modifiedAt == other.modifiedAt,
            chapters.count == other.chapters.count
        else { return false }

        return zip(chapters, other.chapters).allSatisfy { lhs, rhs in
            lhs.id == rhs.id
                && lhs.title == rhs.title
                && lhs.containerURL == rhs.containerURL
                && lhs.pages == rhs.pages
        }
    }

    static func == (lhs: MangaItem, rhs: MangaItem) -> Bool { lhs.id == rhs.id }
    func hash(into hasher: inout Hasher) { hasher.combine(id) }
}

struct ProjectSnapshot: Sendable {
    let projectURL: URL
    let name: String
    let mangas: [MangaItem]
}

/// A root folder opened in the app. Several collections can be active at once.
struct MangaCollection: Identifiable, Sendable {
    let id: UUID
    var name: String
    var directoryURL: URL
    var mangas: [MangaItem]
    var isAvailable: Bool
    var lastMangaID: String?
    var bookmark: Data?

    var mangaCount: Int { mangas.count }
    var chapterCount: Int { mangas.reduce(0) { $0 + $1.chapterCount } }
    var pageCount: Int { mangas.reduce(0) { $0 + $1.pageCount } }
}

// MARK: - Reading state

enum ReadingStatus: String, Sendable {
    case unread
    case reading
    case completed
}

enum LibraryFilter: String, CaseIterable, Identifiable, Sendable {
    case all
    case reading
    case completed

    var id: String { rawValue }

    var title: String {
        switch self {
        case .all: t(.filterAll)
        case .reading: t(.filterReading)
        case .completed: t(.filterCompleted)
        }
    }

    var symbol: String {
        switch self {
        case .all: "square.grid.2x2"
        case .reading: "book"
        case .completed: "checkmark.circle"
        }
    }
}

enum LibrarySortOrder: String, CaseIterable, Sendable {
    case ascending
    case descending

    var toggled: LibrarySortOrder {
        self == .ascending ? .descending : .ascending
    }

    var title: String {
        switch self {
        case .ascending: t(.sortAscending)
        case .descending: t(.sortDescending)
        }
    }

    var symbol: String {
        switch self {
        case .ascending: "arrow.up"
        case .descending: "arrow.down"
        }
    }
}

enum LibrarySort: String, CaseIterable, Identifiable, Sendable {
    case name
    case dateAdded
    case dateModified
    case recent
    case chapterCount
    case pageCount
    case progress

    var id: String { rawValue }

    var title: String {
        switch self {
        case .name: t(.sortName)
        case .dateAdded: t(.sortDateAdded)
        case .dateModified: t(.sortDateModified)
        case .recent: t(.sortRecent)
        case .chapterCount: t(.sortChapters)
        case .pageCount: t(.sortPages)
        case .progress: t(.sortProgress)
        }
    }

    var symbol: String {
        switch self {
        case .name: "textformat.abc"
        case .dateAdded: "calendar"
        case .dateModified: "calendar.badge.clock"
        case .recent: "clock"
        case .chapterCount: "list.number"
        case .pageCount: "doc.on.doc"
        case .progress: "chart.bar"
        }
    }

    var defaultOrder: LibrarySortOrder {
        switch self {
        case .name: .ascending
        case .dateAdded, .dateModified, .recent, .chapterCount, .pageCount, .progress: .descending
        }
    }
}

struct ChapterProgress: Codable, Hashable, Sendable {
    /// Last page index (0-based) that the reader reached.
    var pageIndex: Int
    var isCompleted: Bool
    var updatedAt: Date

    init(pageIndex: Int, isCompleted: Bool, updatedAt: Date = .now) {
        self.pageIndex = pageIndex
        self.isCompleted = isCompleted
        self.updatedAt = updatedAt
    }
}

struct MangaProgress: Codable, Hashable, Sendable {
    var chapters: [String: ChapterProgress]
    var lastChapterID: String?
    var updatedAt: Date

    init(chapters: [String: ChapterProgress] = [:], lastChapterID: String? = nil, updatedAt: Date = .distantPast) {
        self.chapters = chapters
        self.lastChapterID = lastChapterID
        self.updatedAt = updatedAt
    }
}

// MARK: - Reader preferences

enum LayoutMode: String, CaseIterable, Identifiable, Sendable {
    case single
    case spread
    case webtoon

    var id: String { rawValue }

    var title: String {
        switch self {
        case .single: t(.layoutSingle)
        case .spread: t(.layoutSpread)
        case .webtoon: t(.layoutWebtoon)
        }
    }

    var symbol: String {
        switch self {
        case .single: "rectangle.portrait"
        case .spread: "rectangle.split.2x1"
        case .webtoon: "rectangle.stack"
        }
    }

    var shortcutKey: String {
        switch self {
        case .single: "1"
        case .spread: "2"
        case .webtoon: "3"
        }
    }
}

enum FitMode: String, CaseIterable, Identifiable, Sendable {
    case fitHeight
    case fitWidth
    case original

    var id: String { rawValue }

    var title: String {
        switch self {
        case .fitHeight: t(.fitHeight)
        case .fitWidth: t(.fitWidth)
        case .original: t(.fitOriginal)
        }
    }

    var shortTitle: String {
        switch self {
        case .fitHeight: t(.fitHeightShort)
        case .fitWidth: t(.fitWidthShort)
        case .original: "100%"
        }
    }

    var symbol: String {
        switch self {
        case .fitHeight: "arrow.up.and.down"
        case .fitWidth: "arrow.left.and.right"
        case .original: "1.square"
        }
    }

    var shortcutKey: String {
        switch self {
        case .fitHeight: "H"
        case .fitWidth: "W"
        case .original: "O"
        }
    }
}

enum ReadingDirection: String, CaseIterable, Identifiable, Sendable {
    case ltr
    case rtl

    var id: String { rawValue }
    var title: String { self == .rtl ? t(.directionRTL) : t(.directionLTR) }
    var shortTitle: String { self == .rtl ? "RTL" : "LTR" }
}

// MARK: - Geometry helpers

extension CGSize {
    var safeArea: CGFloat { max(width, 1) * max(height, 1) }
    var isUsable: Bool { width.isFinite && height.isFinite && width > 0 && height > 0 }
}

struct ReaderSpread: Identifiable, Hashable, Sendable {
    let id: Int
    let pageIndices: [Int]
}

struct ComputedPageLayout: Sendable {
    let containerSize: CGSize
    let surfaceRect: CGRect
    let pageRects: [CGRect]
    let scale: CGFloat
}
