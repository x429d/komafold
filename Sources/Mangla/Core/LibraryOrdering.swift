import Foundation

/// Pure ordering for the library grid. The caller filters first, then sorts,
/// so pagination always sees the same stable list.
enum LibraryOrdering {
    static func sorted(
        _ mangas: [MangaItem],
        by sort: LibrarySort,
        order: LibrarySortOrder? = nil,
        progress: [String: MangaProgress]
    ) -> [MangaItem] {
        let effectiveOrder = order ?? sort.defaultOrder
        let ascending = effectiveOrder == .ascending

        switch sort {
        case .name:
            return mangas.sorted { lhs, rhs in
                let comparison = lhs.title.localizedStandardCompare(rhs.title)
                if comparison != .orderedSame {
                    return ascending ? (comparison == .orderedAscending) : (comparison == .orderedDescending)
                }
                return ascending ? (lhs.id < rhs.id) : (lhs.id > rhs.id)
            }
        case .dateAdded:
            return mangas.sorted { lhs, rhs in
                compareOptionalDates(lhs.addedAt, rhs.addedAt, ascending: ascending, lhs: lhs, rhs: rhs)
            }
        case .dateModified:
            return mangas.sorted { lhs, rhs in
                compareOptionalDates(
                    lhs.modifiedAt ?? lhs.addedAt,
                    rhs.modifiedAt ?? rhs.addedAt,
                    ascending: ascending,
                    lhs: lhs,
                    rhs: rhs
                )
            }
        case .recent:
            return mangas.sorted { lhs, rhs in
                let leftRaw = progress[lhs.id]?.updatedAt
                let rightRaw = progress[rhs.id]?.updatedAt
                let left = (leftRaw == .distantPast) ? nil : leftRaw
                let right = (rightRaw == .distantPast) ? nil : rightRaw
                return compareOptionalDates(left, right, ascending: ascending, lhs: lhs, rhs: rhs)
            }
        case .chapterCount:
            return mangas.sorted { lhs, rhs in
                if lhs.chapterCount != rhs.chapterCount {
                    return ascending
                        ? (lhs.chapterCount < rhs.chapterCount)
                        : (lhs.chapterCount > rhs.chapterCount)
                }
                return titleOrder(lhs, rhs)
            }
        case .pageCount:
            return mangas.sorted { lhs, rhs in
                if lhs.pageCount != rhs.pageCount {
                    return ascending
                        ? (lhs.pageCount < rhs.pageCount)
                        : (lhs.pageCount > rhs.pageCount)
                }
                return titleOrder(lhs, rhs)
            }
        case .progress:
            return mangas.sorted { lhs, rhs in
                let left = progressFraction(for: lhs, progress: progress)
                let right = progressFraction(for: rhs, progress: progress)
                if left != right {
                    return ascending ? (left < right) : (left > right)
                }
                return titleOrder(lhs, rhs)
            }
        }
    }

    static func progressFraction(for manga: MangaItem, progress: [String: MangaProgress]) -> Double {
        guard manga.pageCount > 0, let mp = progress[manga.id] else { return 0 }
        var readPages = 0
        for chapter in manga.chapters {
            guard let cp = mp.chapters[chapter.id] else { continue }
            if cp.isCompleted {
                readPages += chapter.pageCount
            } else {
                readPages += min(chapter.pageCount, max(0, cp.pageIndex + 1))
            }
        }
        return min(1, Double(readPages) / Double(manga.pageCount))
    }

    private static func compareOptionalDates(
        _ lhsDate: Date?,
        _ rhsDate: Date?,
        ascending: Bool,
        lhs: MangaItem,
        rhs: MangaItem
    ) -> Bool {
        switch (lhsDate, rhsDate) {
        case (let left?, let right?):
            if left != right {
                return ascending ? (left < right) : (left > right)
            }
            return titleOrder(lhs, rhs)
        case (.some, .none):
            return true
        case (.none, .some):
            return false
        case (.none, .none):
            return titleOrder(lhs, rhs)
        }
    }

    private static func titleOrder(_ lhs: MangaItem, _ rhs: MangaItem) -> Bool {
        let order = lhs.title.localizedStandardCompare(rhs.title)
        if order != .orderedSame { return order == .orderedAscending }
        return lhs.id < rhs.id
    }
}
