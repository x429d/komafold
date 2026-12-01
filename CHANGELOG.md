# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [2.0.1] - 2026-12-01

### Fixed

- Next and previous manga navigation in the reader now follows the active library sort order and filter, falling back to the full sorted library if the current manga is filtered out.
- Opening or switching to a manga in the reader now syncs the library's current page (`library_page`) with the newly selected manga so pagination stays aligned when returning to the library.

## [2.0.0] - 2026-12-01

### Changed

- Rewrote Mangla in Rust (edition 2024) with the GPU-rendered Rune UI framework, preserving all existing library, reader, archive, PDF, localization, and persistence features.
- Added cross-platform support for Windows (`%LOCALAPPDATA%\Mangla`, `hayro` PDF rendering, `tar.exe`/`unrar`/`7z` CBR extraction) and Linux (XDG directories, `hayro`, `.tar.gz` and Flatpak packaging).
- Enabled Fit Height (`H`), Fit Width (`W`), and Original (`O`) modes plus anchored zoom/pan in Webtoon mode.
- Restored SwiftUI-matched animations and interaction feel across the app: interactive finger-following page-turn carousel with adjacent page peeking and `0.16s` glide completion, smooth spring sidebar/overlay/card transitions, sliding segmented control pills, and cursor zone feedback.
- Optimized animation performance by prioritizing visible page decodes, keeping non-committing wheel/zoom/turn frames live-only, and avoiding background library layout/blur work during reader sessions.
- Unified page and chapter/manga navigation controls into one row inside the reader sidebar.

### Fixed

- Trackpad two-finger swipes reliably lock axis after initial touch travel, handle light flicks cleanly, and never trigger multiple page turns from post-lift momentum.
- The reader sidebar's previous/next buttons and end-of-chapter pill navigate across mangas in the collection even for single-chapter titles, and switching back to a previous manga restores its saved chapter and page instead of jumping to the last page.

## [1.3.1] - 2026-11-28

### Added

- Spread mode keeps the first page as a cover by default, so subsequent two-page spreads match the artwork. The offset can be switched from the reader sidebar or with `C` in spread mode.
- A searchable chapter picker in the reader opens any chapter without going back to the library (`L`).
- The library supports keyboard navigation: `Cmd+F` focuses search, arrow keys move the card selection, `Return` opens it, and `Esc` clears it.
- Plain `.zip` and `.rar` archives are scanned alongside `.cbz` and `.cbr`, and JPEG XL (`.jxl`) pages are supported.
- The library can be sorted by name, date added, date modified, recently read, chapter count, page count, or reading progress, with ascending/descending order remembered across launches.
- Cached pages are dropped when the system reports memory pressure, without interrupting the page being read.

### Fixed

- Active downloads into a watched collection folder no longer reset the library scroll position, flash empty states, or trigger redundant rescans on temporary download files.
- The card context menu no longer stops at the first 40 chapters; long lists are grouped into ranges.
- The native sidebar toggle is removed on window update events instead of a fixed 0.8-second timer.

## [1.3.0] - 2026-11-02

### Fixed

- Webtoon scrolling no longer stalls in long chapters. The strip keeps its geometry cached, lays out only when pages or the viewport change, creates page views on demand, and stops decoding pages that scrolled out of the window instead of leaving them in a queue.
- Reading progress is written once scrolling pauses, so a hidden library is no longer redrawn for every page that passes through the viewport.

## [1.2.0] - 2026-11-01

### Added

- The library shows 32 manga per page instead of 30.

### Fixed

- Adding more than a few large collections no longer exhausts the app's file descriptors. Folder watching now uses one FSEvents stream per collection instead of one vnode source per directory, so covers, pages, and archives keep loading.

## [1.1.0] - 2026-10-31

### Added

- CBZ and CBR archives are read alongside image folders, with format detection by content and natural page ordering.
- PDF files open as manga or chapters; pages are rasterized on demand and re-rendered sharper when zoomed.
- Loose archives and PDFs at a collection root become individual mangas.
- CBR pages are cached outside the library in `~/Library/Caches/Mangla/Archives/`, bounded by size and age.

## [1.0.0] - 2026-10-30

### Added

- Native macOS library for folder-based manga and comic collections.
- Single-page, two-page spread, and continuous webtoon reading modes with RTL and LTR support.
- AppKit magnification, trackpad panning, smart zoom, click zones, and keyboard navigation.
- Multiple collections, per-collection progress, search, filters, and pagination.
- English and Russian interface selected from the system language.
- Folder watching for new collections, chapters, and pages.
- CI builds, tests, packaged app artifacts, and GitHub Releases.

### Fixed

- Corrupt state files are recovered from a backup instead of silently resetting progress.
- Cancelled scans can no longer publish stale library contents.
- Closing the reader releases decoded pages and bounds concurrent decodes.
- Deeply nested chapters are scanned consistently, and folder errors are logged.
