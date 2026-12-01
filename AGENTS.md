# AGENTS.md

Instructions for AI coding agents working on Komafold.

## Project

Komafold is a native, offline, GPU-rendered manga reader written in Rust (edition 2024) with [Rune](https://github.com/anomalyco/rune). It targets macOS 15+, Windows 10/11, and Linux, makes no network requests, and must never write into a user's manga folders.

Read `README.md` for the product surface and `CONTRIBUTING.md` for the human contribution workflow. This file adds the constraints that are easy for an agent to miss.

## Repository map

- `src/main.rs` — Rune `AppSpec` entry point, native menus, keyboard routing, and headless verification scenes.
- `src/models.rs` — shared value types across layers.
- `src/core/` — scanner, persistence, image/PDF decoding (`macos_native.rs`: ImageIO/CoreGraphics on macOS, `image` + `hayro` on Windows/Linux), prefetching, localization, ordering, reader geometry/shortcuts, and filesystem watcher.
- `src/state/` — `AppState` (collections, scanning, progress, persistence) and `ReadingSession` (one open reading session).
- `src/ui/` — declarative Rune UI (`theme`, `welcome`, `sidebar`, `library`, `reader`, `reader_sidebar`, `reader_overlays`).
- `src/tests.rs` — unit, integration, E2E, and headless Rune `Runtime` UI tests.
- `packaging/` — Linux `.desktop`, AppStream metainfo, icon, and Flatpak manifest (`packaging/flatpak/com.komafold.reader.yml`).
- `Scripts/` — macOS app assembly, packaging, release notes, publishing, and icon generation.
- `.github/workflows/ci.yml` — CI (macOS, Linux, Windows + Flatpak) and automatic releases.

## Required checks

Run these before committing or opening a PR:

```bash
RUSTFLAGS="-D warnings" cargo build --release
RUSTFLAGS="-D warnings" cargo test
cargo fmt --check
```

The release build and tests must have zero warnings and the full test suite must be green. Behavior changes and bug fixes need a regression test.

To build the macOS app bundle or release assets:

```bash
./Scripts/build-app.sh release
./Scripts/package-app.sh
```

The version comes only from `VERSION`; do not hard-code a version in source or scripts. `KOMAFOLD_BUILD_NUMBER` overrides `CFBundleVersion` for CI.

## Code rules

- Keep UI rendering declarative in `src/ui/` and business logic testable in `src/core/` and `src/state/`.
- No `.unwrap()` or `.expect()` in production paths where a failure affects state, bookmarks, or user data. Log failures with `log` or surface them in the UI.
- No new network APIs, telemetry, analytics, or writes to library folders.
- Keep comments focused on why: invariants, ordering, platform quirks, workarounds. Do not add change history or commented-out code.
- Format code with `cargo fmt`.
- Keep access control as tight as possible.
- On non-macOS targets, remember Rune sets both `mods.cmd` and `mods.ctrl` for `Ctrl` shortcuts; gate macOS-only `m.ctrl` guards with `#[cfg(target_os = "macos")]`.

## Concurrency

- Scans run on background threads (`std::thread`). Cancellation cannot interrupt a filesystem walk, so `ScanGeneration` is the source of truth: only the newest generation may apply a snapshot or clear scan state.
- `ImagePrefetcher` prioritizes visible loads over speculative loads, and `release_memory()` bumps an epoch so in-flight decodes cannot repopulate the cache after the reader closes.
- Closing the reader clears in-flight metadata receivers, resets `ReadingSession`, and releases memory.

## Persistence

- All state writes go through `StateStore`; keep atomic writes and the `state.json.bak` fallback.
- A corrupt or unreadable `state.json` is quarantined, never overwritten silently.
- Progress is keyed by collection UUID, then relative manga/chapter paths. Do not change that schema without a migration and a round-trip test.
- Headless scenes and tests must keep `persistence_enabled = false` on both `AppState` and `AppPreferences` so tests never touch user config files.

## Localization

- Every user-visible string belongs in `src/core/localization.rs` with both English and Russian entries in `LocKey` / `Localization::text`.
- Brand text, numeric labels, format names, and key glyphs such as `Esc` are exempt.
- Russian plurals follow one/few/many, including the 11–14 exception. Update `localization_language_resolution_and_plurals` in `src/tests.rs` for any new counted noun.
- The only allowed Cyrillic outside `src/core/localization.rs` is justified test fixtures.

## Scanner and watcher

- Supported layouts are collection → manga → pages and collection → manga → chapter → pages. A collection root may also be a manga. Image folders, `.cbz`/`.cbr`/`.zip`/`.rar` files, and `.pdf` files can be mixed at either level.
- Inside a manga folder, image folders and archive/PDF files each become a chapter; a loose archive or PDF at the collection root becomes its own manga.
- Traversal stops at 8 folder levels; truncation and unreadable folders and archives must be logged.
- Folder watching uses `notify` per collection root and ignores non-structural events and temporary download files so reading pages or archives cannot trigger rescans.
- Ignore hidden files, `__MACOSX`, AppleDouble companions, and symlinks, both on disk and inside archives.

## Archives and PDFs

- ZIP (`.cbz`/`.zip`) is read in-process with `zip`; stored and deflate entries are supported. RAR (`.cbr`/`.rar`) goes through `bsdtar` (or `unrar`/`7z` fallback on Windows/Linux) and never through a shell: pass arguments as an array.
- Archive format is detected from magic bytes, not from the extension.
- Scanning must never extract an archive. Archive listings are cached by path, size, and modification date; batch RAR extraction happens only when a chapter opens.
- RAR extraction goes to the platform cache directory (`~/Library/Caches/Komafold/Archives/` on macOS, `%LOCALAPPDATA%\Komafold\Cache\Archives` on Windows, `$XDG_CACHE_HOME/komafold/archives` on Linux), keyed by a hash of the archive identity, with a `.komafold-ready` marker, a 2 GB cap, and a 14-day age cap. Never write extracted pages into a collection folder.
- Archive entry paths are untrusted: reject absolute paths, `..` components, hidden components, and `__MACOSX`. Remove extracted symlinks before publishing the cache.
- PDF pages are rasterized with CoreGraphics on macOS and `hayro` on Windows/Linux at ~2x page size, plus a sharper re-render on strong zoom (`zoom >= 2.2`). Page counts and aspect ratios come from the page box, not from rendering.

## Git and release

- `master` is PR-only: no direct pushes, no force-push, no deletion. Open a pull request; all CI checks (`Build and test`, `Build and test (Linux)`, `Build and test (Windows)`) must pass before merge.
- Use Conventional Commits and one concern per commit.
- Merging to `master` runs CI. If `v<VERSION>` does not exist, CI creates a stable release; otherwise it replaces the rolling `nightly` prerelease.
- Do not tag, publish, or change repository visibility without explicit maintainer approval.
- Do not commit `target/`, `Komafold.app/`, `dist/`, `.review/`, personal paths, secrets, or private library screenshots.
- Keep release notes in `CHANGELOG.md` under the matching version heading; CI extracts them with `Scripts/release-notes.sh`.
