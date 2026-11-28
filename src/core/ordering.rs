use crate::core::localization::{LocKey, Localization};
use crate::models::{ChapterItem, LibrarySort, LibrarySortOrder, MangaItem, MangaProgress};
use std::cmp::Ordering;
use std::collections::HashMap;
use std::ops::Range;

/// Natural numeric-aware, case-insensitive comparison matching Finder / `localizedStandardCompare`.
pub fn localized_standard_compare(lhs: &str, rhs: &str) -> Ordering {
    let mut a = lhs.chars().peekable();
    let mut b = rhs.chars().peekable();

    loop {
        match (a.peek().copied(), b.peek().copied()) {
            (None, None) => return Ordering::Equal,
            (None, Some(_)) => return Ordering::Less,
            (Some(_), None) => return Ordering::Greater,
            (Some(ca), Some(cb)) if ca.is_ascii_digit() && cb.is_ascii_digit() => {
                let mut a_zeros = 0usize;
                while a.peek() == Some(&'0') {
                    a_zeros += 1;
                    a.next();
                }
                let mut b_zeros = 0usize;
                while b.peek() == Some(&'0') {
                    b_zeros += 1;
                    b.next();
                }

                let mut a_digits = String::new();
                while let Some(&c) = a.peek()
                    && c.is_ascii_digit()
                {
                    a_digits.push(c);
                    a.next();
                }
                let mut b_digits = String::new();
                while let Some(&c) = b.peek()
                    && c.is_ascii_digit()
                {
                    b_digits.push(c);
                    b.next();
                }

                let len_ord = a_digits.len().cmp(&b_digits.len());
                if len_ord != Ordering::Equal {
                    return len_ord;
                }
                let num_ord = a_digits.cmp(&b_digits);
                if num_ord != Ordering::Equal {
                    return num_ord;
                }
                let zero_ord = a_zeros.cmp(&b_zeros);
                if zero_ord != Ordering::Equal {
                    return zero_ord;
                }
            }
            (Some(ca), Some(cb)) => {
                a.next();
                b.next();
                let la: String = ca.to_lowercase().collect();
                let lb: String = cb.to_lowercase().collect();
                let ord = la.cmp(&lb);
                if ord != Ordering::Equal {
                    return ord;
                }
                let exact = ca.cmp(&cb);
                if exact != Ordering::Equal {
                    // Defer exact-case tiebreaking only if strings otherwise differ; keep scanning
                    // unless rest is equal? For simplicity, check exact only at the end or compare lowercase.
                    // Actually, matching Swift's case-insensitive primary pass:
                    let _ = exact;
                }
            }
        }
    }
}

pub struct LibraryOrdering;

impl LibraryOrdering {
    pub fn sorted(
        mangas: &[MangaItem],
        sort: LibrarySort,
        order: Option<LibrarySortOrder>,
        progress: &HashMap<String, MangaProgress>,
    ) -> Vec<MangaItem> {
        let effective_order = order.unwrap_or_else(|| sort.default_order());
        let ascending = effective_order == LibrarySortOrder::Ascending;
        let mut items = mangas.to_vec();

        items.sort_by(|lhs, rhs| match sort {
            LibrarySort::Name => {
                let cmp = localized_standard_compare(&lhs.title, &rhs.title);
                if cmp != Ordering::Equal {
                    if ascending { cmp } else { cmp.reverse() }
                } else if ascending {
                    lhs.id.cmp(&rhs.id)
                } else {
                    rhs.id.cmp(&lhs.id)
                }
            }
            LibrarySort::DateAdded => {
                Self::compare_optional_dates(lhs.added_at, rhs.added_at, ascending, lhs, rhs)
            }
            LibrarySort::DateModified => Self::compare_optional_dates(
                lhs.modified_at.or(lhs.added_at),
                rhs.modified_at.or(rhs.added_at),
                ascending,
                lhs,
                rhs,
            ),
            LibrarySort::Recent => {
                let left = progress
                    .get(&lhs.id)
                    .map(|p| p.updated_at)
                    .filter(|&d| d != chrono::DateTime::<chrono::Utc>::MIN_UTC)
                    .map(|d| d.timestamp_millis());
                let right = progress
                    .get(&rhs.id)
                    .map(|p| p.updated_at)
                    .filter(|&d| d != chrono::DateTime::<chrono::Utc>::MIN_UTC)
                    .map(|d| d.timestamp_millis());
                Self::compare_optional_dates(left, right, ascending, lhs, rhs)
            }
            LibrarySort::ChapterCount => {
                if lhs.chapter_count() != rhs.chapter_count() {
                    let cmp = lhs.chapter_count().cmp(&rhs.chapter_count());
                    if ascending { cmp } else { cmp.reverse() }
                } else {
                    Self::title_order(lhs, rhs)
                }
            }
            LibrarySort::PageCount => {
                if lhs.page_count() != rhs.page_count() {
                    let cmp = lhs.page_count().cmp(&rhs.page_count());
                    if ascending { cmp } else { cmp.reverse() }
                } else {
                    Self::title_order(lhs, rhs)
                }
            }
            LibrarySort::Progress => {
                let left = Self::progress_fraction(lhs, progress);
                let right = Self::progress_fraction(rhs, progress);
                if (left - right).abs() > f64::EPSILON {
                    let cmp = left.partial_cmp(&right).unwrap_or(Ordering::Equal);
                    if ascending { cmp } else { cmp.reverse() }
                } else {
                    Self::title_order(lhs, rhs)
                }
            }
        });

        items
    }

    pub fn progress_fraction(manga: &MangaItem, progress: &HashMap<String, MangaProgress>) -> f64 {
        let total = manga.page_count();
        if total == 0 {
            return 0.0;
        }
        let Some(mp) = progress.get(&manga.id) else {
            return 0.0;
        };
        let mut read_pages = 0usize;
        for chapter in &manga.chapters {
            let Some(cp) = mp.chapters.get(&chapter.id) else {
                continue;
            };
            if cp.is_completed {
                read_pages += chapter.page_count();
            } else {
                read_pages += (cp.page_index + 1).min(chapter.page_count());
            }
        }
        (read_pages as f64 / total as f64).min(1.0)
    }

    fn compare_optional_dates(
        lhs_date: Option<i64>,
        rhs_date: Option<i64>,
        ascending: bool,
        lhs: &MangaItem,
        rhs: &MangaItem,
    ) -> Ordering {
        match (lhs_date, rhs_date) {
            (Some(l), Some(r)) => {
                if l != r {
                    let cmp = l.cmp(&r);
                    if ascending { cmp } else { cmp.reverse() }
                } else {
                    Self::title_order(lhs, rhs)
                }
            }
            (Some(_), None) => Ordering::Less,
            (None, Some(_)) => Ordering::Greater,
            (None, None) => Self::title_order(lhs, rhs),
        }
    }

    fn title_order(lhs: &MangaItem, rhs: &MangaItem) -> Ordering {
        let ord = localized_standard_compare(&lhs.title, &rhs.title);
        if ord != Ordering::Equal {
            ord
        } else {
            lhs.id.cmp(&rhs.id)
        }
    }
}

pub struct LibraryPagination;

impl LibraryPagination {
    pub const DEFAULT_PAGE_SIZE: usize = 32;

    pub fn page_count(total: usize, page_size: usize) -> usize {
        if total == 0 || page_size == 0 {
            return 1;
        }
        total.div_ceil(page_size)
    }

    pub fn clamped_page(page: usize, total: usize, page_size: usize) -> usize {
        page.min(Self::page_count(total, page_size).saturating_sub(1))
    }

    pub fn range(total: usize, page: usize, page_size: usize) -> Range<usize> {
        if total == 0 || page_size == 0 {
            return 0..0;
        }
        let clamped = Self::clamped_page(page, total, page_size);
        let start = clamped * page_size;
        start..(start + page_size).min(total)
    }

    pub fn range_label(total: usize, page: usize, page_size: usize, loc: Localization) -> String {
        let range = Self::range(total, page, page_size);
        if range.is_empty() {
            return loc.text(LocKey::RangeEmpty).to_owned();
        }
        loc.text(LocKey::RangeLabel)
            .replacen("{}", &(range.start + 1).to_string(), 1)
            .replacen("{}", &range.end.to_string(), 1)
            .replacen("{}", &total.to_string(), 1)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LibraryMoveDirection {
    Left,
    Right,
    Up,
    Down,
}

pub struct LibrarySelection;

impl LibrarySelection {
    pub fn move_selection(
        current_id: Option<&str>,
        direction: LibraryMoveDirection,
        mangas: &[MangaItem],
        columns: usize,
    ) -> Option<String> {
        if mangas.is_empty() {
            return None;
        }
        let Some(current) = current_id.and_then(|id| mangas.iter().position(|m| m.id == id)) else {
            return mangas.first().map(|m| m.id.clone());
        };
        let cols = columns.max(1) as isize;
        let step: isize = match direction {
            LibraryMoveDirection::Left => -1,
            LibraryMoveDirection::Right => 1,
            LibraryMoveDirection::Up => -cols,
            LibraryMoveDirection::Down => cols,
        };
        let target = (current as isize + step).clamp(0, (mangas.len() - 1) as isize) as usize;
        Some(mangas[target].id.clone())
    }
}

#[derive(Clone, Debug)]
pub struct IndexedChapter {
    pub index: usize,
    pub chapter: ChapterItem,
}

pub struct ChapterIndex;

impl ChapterIndex {
    pub fn entries(chapters: &[ChapterItem], query: &str) -> Vec<IndexedChapter> {
        let trimmed = query.trim().to_lowercase();
        chapters
            .iter()
            .enumerate()
            .filter_map(|(index, chapter)| {
                if trimmed.is_empty() || chapter.title.to_lowercase().contains(&trimmed) {
                    Some(IndexedChapter {
                        index,
                        chapter: chapter.clone(),
                    })
                } else {
                    None
                }
            })
            .collect()
    }
}

#[derive(Clone, Debug)]
pub struct ChapterMenuGroup {
    pub lower_bound: usize,
    pub upper_bound: usize,
    pub chapters: Vec<ChapterItem>,
}

pub struct ChapterMenu;

impl ChapterMenu {
    pub const GROUP_SIZE: usize = 40;

    pub fn groups(chapters: &[ChapterItem]) -> Vec<ChapterMenuGroup> {
        if chapters.is_empty() {
            return Vec::new();
        }
        chapters
            .chunks(Self::GROUP_SIZE)
            .enumerate()
            .map(|(chunk_idx, slice)| {
                let start = chunk_idx * Self::GROUP_SIZE;
                let end = start + slice.len();
                ChapterMenuGroup {
                    lower_bound: start + 1,
                    upper_bound: end,
                    chapters: slice.to_vec(),
                }
            })
            .collect()
    }
}
