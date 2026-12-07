# Komafold

[![Rust](https://img.shields.io/badge/Rust-2024-000000?logo=rust&logoColor=white)](https://www.rust-lang.org/)
[![Rune](https://img.shields.io/badge/UI-Rune_(wgpu)-38bdf8)](https://github.com/anomalyco/rune)
[![Platform](https://img.shields.io/badge/Platform-macOS%20%7C%20Windows%20%7C%20Linux-64748b)](#)
[![License: MIT](https://img.shields.io/badge/License-MIT-green.svg)](LICENSE)

A native, offline, GPU-rendered manga reader for **macOS, Windows, and Linux** built with Rust and [Rune](https://github.com/anomalyco/rune). No web view, no network access, and no writes into your manga folders.

## Screenshots

![Library: a collection of covers with reading status and a Continue Reading row](docs/screenshots/library.png)

*Library — covers, reading status, filters, and Continue Reading.*

![Reader: a single page with the page sidebar open](docs/screenshots/reader.png)

*Reader — single page with the page sidebar open.*

The screenshots use [Pepper&Carrot](https://www.peppercarrot.com/) by David Revoy (CC BY 4.0) as demo content.

## Features

- Multiple collection folders open at once, with persistent state across launches.
- Grid library with covers, reading status, filters, search, sorting, 32 items per page, and keyboard selection.
- Library sorting by name, date added, date modified, recently read, chapter count, page count, or reading progress; the choice is remembered.
- Single-page, two-page spread, and continuous webtoon reading modes.
- Fit to height, fit to width, and 1:1 original size across all reader modes (including Webtoon).
- Spread mode keeps the first page as a cover by default, so real two-page spreads line up; the offset can be turned off.
- A searchable chapter picker inside the reader jumps to any chapter without returning to the library.
- RTL and LTR reading directions; wide scans stay on their own spread.
- GPU-accelerated zoom from 1x to 5x, anchored at the pointer, with trackpad pinch, wheel zoom, and drag panning in both page and webtoon modes.
- Click zones, two-finger swipes, mouse side buttons, keyboard shortcuts, and a shortcut cheat sheet.
- Per-collection progress for every manga and chapter, restored on launch.
- English and Russian interface, selected from the system language (or `KOMAFOLD_LANGUAGE`).
- Folder watching for new manga, chapters, and pages without stalling active downloads.
- Image folders, CBZ/ZIP/CBR/RAR archives, and PDF files in the same collection.

## Requirements

- **macOS**: macOS 15 or later (Apple Silicon / Intel, Metal).
- **Windows**: Windows 10 or 11 (x86_64).
- **Linux**: x86_64 with Vulkan or OpenGL (`libfontconfig`, `libdbus-1`, `libxkbcommon`, Wayland or X11). For `.cbr`/`.rar` support, install `bsdtar` (`libarchive-tools`), `unrar`, or `7z`.
- **From source**: Rust toolchain (`rustc` / `cargo`, edition 2024).

## Install

Download the package for your platform from [Releases](https://github.com/x429d/komafold/releases):

- **macOS**: `Komafold-<version>-macos.zip` — unzip and move `Komafold.app` to Applications. The current build is ad-hoc signed and not notarized; on first launch right-click the app and choose **Open** (or **System Settings > Privacy & Security > Open Anyway**).
- **Windows**: `Komafold-<version>-windows-x86_64.zip` — unzip and run `komafold.exe`.
- **Linux (tarball)**: `Komafold-<version>-linux-x86_64.tar.gz` — extract and run `./komafold` (or install the included `.desktop` file and icon).
- **Linux (Flatpak)**: `Komafold-<version>-linux-x86_64.flatpak` — install with:
  ```bash
  flatpak install --user Komafold-<version>-linux-x86_64.flatpak
  flatpak run com.komafold.reader
  ```

### Build from source

```bash
RUSTFLAGS="-D warnings" cargo build --release
RUSTFLAGS="-D warnings" cargo test
```

On macOS, to assemble and ad-hoc sign `Komafold.app`:

```bash
./Scripts/build-app.sh release
open Komafold.app
```

`Scripts/build-app.sh` reads the version from `VERSION`, writes it into `Info.plist`, and ad-hoc signs the bundle. For a debug bundle, run `./Scripts/build-app.sh debug`.

## Usage

Add one or more folders with **Add Collection** (`Cmd+O` on macOS, `Ctrl+O` on Windows/Linux). Folders, archives, and PDFs can be mixed freely:

```text
Collection/
  Manga/
    001.webp
    002.jpg
  Manga with chapters/
    Chapter 01/
      001.png
    Chapter 02.cbz
    Chapter 03.pdf
  One Shot.cbz
```

A collection folder may itself be a single manga. Inside a manga folder, image folders and archive/PDF files each become one chapter; a loose `.cbz`, `.cbr`, `.zip`, `.rar`, or `.pdf` at the collection root becomes its own manga. Pages are sorted naturally by name without the extension, so `1.webp`, `2.jpg`, and `10.png` stay in order.

Supported page images are `.webp`, `.jpg`, `.jpeg`, `.png`, `.avif`, `.heic`, and `.jxl` (on macOS via ImageIO; common formats via `image` on Windows/Linux). Archives may be `.cbz`, `.cbr`, `.zip`, or `.rar`; their format is detected from the file contents, so a RAR renamed to `.cbz` (or a ZIP renamed to `.cbr`) still opens. Hidden files, `__MACOSX`, AppleDouble companions, and symlinks are ignored, both on disk and inside archives.

Development flags:

```bash
cargo run -- --project /path/to/library
KOMAFOLD_LANGUAGE=ru cargo run -- --project /path/to/library
```

| Action | Keys |
| --- | --- |
| Previous / next page (visual) | `Left` / `Right`, `A` / `D` |
| Previous / next page (reading order) | `,` / `.`, `K` / `J` |
| Screen or page forward / back | `Space` / `Shift+Space`, `Page Down` / `Page Up` |
| Previous / next chapter | `[` / `]`, `Cmd+Left` / `Cmd+Right` (`Ctrl` on Win/Linux) |
| Chapter list | `L` |
| Single page / spread / webtoon | `1` / `2` / `3` |
| Reading direction | `T` |
| Cover-page offset (spread) | `C` |
| Fit height / width / actual size | `H` / `W` / `O` |
| Zoom in / out / reset | `+` / `-` / `0` |
| Go to page | `G`, type a number, `Enter` |
| Full screen | `F`, `F11` (Win/Linux), or `Ctrl+Cmd+F` (macOS) |
| Shortcut cheat sheet | `?` |
| Back to library | `Esc` or `Cmd+Shift+W` (`Ctrl+Shift+W` on Win/Linux) |

Reader commands are read by physical key position, so they work on non-US layouts. The in-app cheat sheet lists the mouse and trackpad gestures as well. In the library, `Cmd+F` / `Ctrl+F` focuses search, the arrow keys move the card selection, `Return` opens it, and `Esc` clears it.

## Limitations

- CBZ and plain ZIP archives are read natively in-process. CBR and plain RAR archives use `bsdtar` (`libarchive`) or `unrar`/`7z` if available on the system. Password-protected or unsupported archives are skipped, and the skip is logged.
- PDF pages are rendered on demand (CoreGraphics on macOS, `hayro` on Windows/Linux) at about 2x their page size, with a sharper re-render when the zoom passes 2.2x.
- Extracted CBR pages are cached outside your manga folders (capped at 2 GB and 14 days). Nothing is ever written next to your manga.
- Chapter traversal stops at 8 folder levels. Deeper folders are skipped and the skip is logged.
- Folder watching ignores non-structural file events and partial downloads so active downloads or page reads do not stall the library.
- Progress is keyed by folder path. Renaming a manga or chapter outside the app starts that item from zero.
- Actual Size maps one image pixel to one logical point. On a HiDPI / Retina display this is deliberately larger than one physical pixel.
- Library pagination is fixed at 32 manga per page. The card context menu groups long chapter lists into ranges of 40; the reader's chapter picker lists every chapter.
- One window and one `state.json` per user.

## Privacy

Komafold makes no network requests and has no telemetry or analytics. It only reads the folders you add. State and reading progress are stored atomically (`state.json` + `state.json.bak` fallback) in:

- **macOS**: `~/Library/Application Support/Komafold/` (cache: `~/Library/Caches/Komafold/`)
- **Windows**: `%LOCALAPPDATA%\Komafold\` (cache: `%LOCALAPPDATA%\Komafold\Cache\`)
- **Linux**: `$XDG_CONFIG_HOME/komafold/` (cache: `$XDG_CACHE_HOME/komafold/`)

## Architecture

`src/` is split into `models`, `core`, `state`, and `ui`. `AppState` owns collections, scanning, progress, and persistence. `ReadingSession` owns one open chapter and its navigation state. Rune views (`ui::welcome`, `ui::sidebar`, `ui::library`, `ui::reader`, `ui::reader_sidebar`, `ui::reader_overlays`) render the entire interface on the GPU. `LibraryScanner` walks the filesystem, `ImagePrefetcher` / `ThumbnailProvider` decode off the UI thread, and `StateStore` persists state.

## Contributing and License

Read [CONTRIBUTING.md](CONTRIBUTING.md) before opening a pull request. Report security issues through [SECURITY.md](SECURITY.md). Komafold is released under the [MIT License](LICENSE).
