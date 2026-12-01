use crate::core::archive::{
    ArchiveError, ArchiveFormat, ArchiveListing, ComicArchiveFormat, ZipArchiveReader,
};
use crate::core::image_pipeline::{ImagePrefetcher, PageImageLoader, PageImageState};
use crate::core::localization::{AppLanguage, CountedNoun, LocKey, Localization};
use crate::core::macos_native as native;
use crate::core::ordering::{
    ChapterIndex, ChapterMenu, LibraryMoveDirection, LibraryOrdering, LibraryPagination,
    LibrarySelection, localized_standard_compare,
};
use crate::core::persistence::{LibraryState, StateStore, StoredCollection};
use crate::core::reader_logic::{
    PageLayoutCalculator, ReaderClickAction, ReaderInteraction, ReaderKeyCommand, ReaderScrollAxis,
    ReaderShortcuts, ReaderSideZone, SpreadBuilder, WebtoonStripLayout,
};
use crate::core::scanner::{LibraryScanError, LibraryScanner, ScanGeneration};
use crate::core::watcher::ProjectWatcher;
use crate::models::{
    ChapterItem, FitMode, LayoutMode, LibraryFilter, LibrarySort, LibrarySortOrder, MangaItem,
    PageRenderQuality, PageSlot, PageSource, ReadingDirection,
};
use crate::state::app_state::AppState;
use crate::state::reading_session::{ReadingSession, WebtoonSeekRequest};
use crate::{
    handle_key, root_view, scene_chapters, scene_help, scene_library, scene_reader, scene_welcome,
};
use notify::EventKind;
use notify::event::{CreateKind, ModifyKind, RemoveKind, RenameMode};
use rune::{Env, GesturePhase, Key, KeyEvent, Mods, PhysicalKeyCode, Runtime, WheelEvent};
use std::collections::HashMap;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use uuid::Uuid;

struct TempDir(PathBuf);

impl TempDir {
    fn new(prefix: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("{prefix}-{}", Uuid::new_v4()));
        fs::create_dir_all(&dir).expect("create temp dir");
        Self(dir)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn png_bytes(w: u32, h: u32) -> Vec<u8> {
    let img = image::RgbaImage::from_pixel(w, h, image::Rgba([220, 82, 58, 255]));
    let mut cursor = std::io::Cursor::new(Vec::new());
    img.write_to(&mut cursor, image::ImageFormat::Png)
        .expect("encode png");
    cursor.into_inner()
}

fn build_zip(entries: &[(&str, &[u8], bool)]) -> Vec<u8> {
    let mut buf = std::io::Cursor::new(Vec::new());
    {
        let mut writer = zip::ZipWriter::new(&mut buf);
        for (name, data, deflate) in entries {
            let method = if *deflate {
                zip::CompressionMethod::Deflated
            } else {
                zip::CompressionMethod::Stored
            };
            let opts = zip::write::SimpleFileOptions::default().compression_method(method);
            writer.start_file(*name, opts).expect("start zip entry");
            writer.write_all(data).expect("write zip entry");
        }
        writer.finish().expect("finish zip");
    }
    buf.into_inner()
}

fn minimal_pdf_bytes() -> Vec<u8> {
    let objects = [
        "1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n",
        "2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n",
        "3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 300] >>\nendobj\n",
    ];
    let mut pdf = b"%PDF-1.4\n".to_vec();
    let mut offsets = Vec::new();
    for obj in objects {
        offsets.push(pdf.len());
        pdf.extend_from_slice(obj.as_bytes());
    }
    let xref_pos = pdf.len();
    pdf.extend_from_slice(b"xref\n0 4\n0000000000 65535 f \n");
    for off in offsets {
        pdf.extend_from_slice(format!("{off:010} 00000 n \n").as_bytes());
    }
    pdf.extend_from_slice(
        format!("trailer\n<< /Size 4 /Root 1 0 R >>\nstartxref\n{xref_pos}\n%%EOF\n").as_bytes(),
    );
    pdf
}

// MARK: - Localization

#[test]
fn localization_language_resolution_and_plurals() {
    assert_eq!(
        AppLanguage::resolve(&["ru-RU".into()]),
        AppLanguage::Russian
    );
    assert_eq!(
        AppLanguage::resolve(&["en-US".into()]),
        AppLanguage::English
    );
    assert_eq!(
        AppLanguage::resolve(&["en-RU".into(), "ru-RU".into()]),
        AppLanguage::English
    );
    assert_eq!(
        AppLanguage::resolve(&["de-DE".into(), "ru-RU".into(), "en-US".into()]),
        AppLanguage::Russian
    );
    assert_eq!(
        AppLanguage::resolve(&["ja-JP".into()]),
        AppLanguage::English
    );

    let en = Localization::with_language(AppLanguage::English);
    let ru = Localization::with_language(AppLanguage::Russian);

    for &key in LocKey::ALL {
        assert!(!en.text(key).is_empty(), "Empty English for {key:?}");
        assert!(!ru.text(key).is_empty(), "Empty Russian for {key:?}");
    }

    assert_eq!(en.counted(0, CountedNoun::Page, false), "0 pages");
    assert_eq!(en.counted(1, CountedNoun::Page, false), "1 page");
    assert_eq!(en.counted(2, CountedNoun::Page, false), "2 pages");
    assert_eq!(ru.counted(1, CountedNoun::Page, false), "1 страница");
    assert_eq!(ru.counted(2, CountedNoun::Page, false), "2 страницы");
    assert_eq!(ru.counted(5, CountedNoun::Page, false), "5 страниц");
    assert_eq!(ru.counted(11, CountedNoun::Page, false), "11 страниц");
    assert_eq!(ru.counted(21, CountedNoun::Page, false), "21 страница");
    assert_eq!(ru.counted(22, CountedNoun::Page, false), "22 страницы");
    assert_eq!(ru.counted(111, CountedNoun::Chapter, false), "111 глав");
    assert_eq!(ru.counted(21, CountedNoun::Manga, false), "21 манга");
    assert_eq!(ru.counted(22, CountedNoun::Manga, false), "22 манги");
    assert_eq!(ru.counted(25, CountedNoun::Manga, false), "25 манг");
    assert_eq!(ru.counted(1, CountedNoun::Collection, false), "1 коллекция");
    assert_eq!(ru.counted(3, CountedNoun::Collection, false), "3 коллекции");
    assert_eq!(ru.counted(5, CountedNoun::Collection, false), "5 коллекций");
    assert_eq!(en.counted(12, CountedNoun::Chapter, true), "12 ch.");
    assert_eq!(ru.counted(120, CountedNoun::Page, true), "120 стр.");
}

// MARK: - Scanner & Ordering

#[test]
fn scanner_natural_sort_and_layouts() {
    let dir = TempDir::new("komafold-scan");
    let manga = dir.path().join("Berserk");
    fs::create_dir_all(&manga).unwrap();
    for name in ["20.webp", "1.webp", "10.jpg", "2.webp", "3.jpg"] {
        fs::write(manga.join(name), b"img").unwrap();
    }
    fs::write(manga.join(".hidden.jpg"), b"x").unwrap();

    let snap = LibraryScanner::scan(dir.path()).unwrap();
    assert_eq!(snap.mangas.len(), 1);
    let ch = &snap.mangas[0].chapters[0];
    let names: Vec<String> = ch.pages.iter().map(|p| p.name()).collect();
    assert_eq!(names, vec!["1", "2", "3", "10", "20"]);
}

#[test]
fn scanner_root_cover_does_not_swallow_chapters_and_deep_nesting_works() {
    let dir = TempDir::new("komafold-deep");
    let manga = dir.path().join("Blue Period");
    fs::create_dir_all(&manga).unwrap();
    fs::write(manga.join("cover.jpg"), b"x").unwrap();
    let ch = manga.join("Season 1");
    fs::create_dir_all(&ch).unwrap();
    for i in 1..=3 {
        fs::write(ch.join(format!("{i}.png")), b"x").unwrap();
    }

    let deep_manga = dir.path().join("Deep");
    let deep_ch = deep_manga
        .join("Part 1")
        .join("Part 2")
        .join("Part 3")
        .join("Part 4");
    fs::create_dir_all(&deep_ch).unwrap();
    fs::write(deep_ch.join("001.jpg"), b"x").unwrap();

    let snap = LibraryScanner::scan(dir.path()).unwrap();
    assert_eq!(snap.mangas.len(), 2);
    let bp = snap
        .mangas
        .iter()
        .find(|m| m.title == "Blue Period")
        .unwrap();
    assert_eq!(bp.chapters.len(), 1);
    assert_eq!(bp.chapters[0].title, "Season 1");
    assert_eq!(bp.chapters[0].page_count(), 3);

    let deep = snap.mangas.iter().find(|m| m.title == "Deep").unwrap();
    assert_eq!(deep.chapters.len(), 1);
    assert_eq!(deep.chapters[0].title, "Part 1/Part 2/Part 3/Part 4");
}

#[test]
fn scanner_project_root_can_be_a_manga_and_loose_cbz_is_scanned() {
    let dir = TempDir::new("komafold-root-manga");
    for i in 1..=3 {
        fs::write(dir.path().join(format!("{i}.png")), b"x").unwrap();
    }
    let snap = LibraryScanner::scan(dir.path()).unwrap();
    assert_eq!(snap.mangas.len(), 1);
    assert_eq!(snap.mangas[0].page_count(), 3);

    let arc_dir = TempDir::new("komafold-arc-col");
    let page = png_bytes(4, 6);
    let zip_data = build_zip(&[("10.png", &page, false), ("2.png", &page, true)]);
    fs::write(arc_dir.path().join("Akira.cbz"), zip_data).unwrap();
    let snap2 = LibraryScanner::scan(arc_dir.path()).unwrap();
    assert_eq!(snap2.mangas.len(), 1);
    assert_eq!(snap2.mangas[0].title, "Akira");
    let page_names: Vec<String> = snap2.mangas[0].chapters[0]
        .pages
        .iter()
        .map(|p| p.name())
        .collect();
    assert_eq!(page_names, vec!["2", "10"]);
}

#[test]
fn scanner_missing_root_and_file_root_return_expected_errors() {
    let missing = PathBuf::from(format!("/tmp/komafold-nonexistent-{}", Uuid::new_v4()));
    let err = LibraryScanner::scan(&missing).unwrap_err();
    assert!(matches!(err, LibraryScanError::Unreadable(_)));

    let dir = TempDir::new("komafold-file-root");
    let file_path = dir.path().join("file.txt");
    fs::write(&file_path, b"hi").unwrap();
    let err2 = LibraryScanner::scan(&file_path).unwrap_err();
    assert!(matches!(err2, LibraryScanError::NotADirectory(_)));
}

#[test]
fn ordering_pagination_selection_and_chapter_groups() {
    assert_eq!(
        localized_standard_compare("Chapter 2", "Chapter 10"),
        std::cmp::Ordering::Less
    );
    assert_eq!(LibraryPagination::page_count(0, 32), 1);
    assert_eq!(LibraryPagination::page_count(32, 32), 1);
    assert_eq!(LibraryPagination::page_count(33, 32), 2);
    assert_eq!(LibraryPagination::range(65, 1, 32), 32..64);
    assert_eq!(LibraryPagination::range(65, 2, 32), 64..65);

    let items: Vec<MangaItem> = ["a", "b", "c", "d", "e"]
        .into_iter()
        .map(|id| MangaItem {
            id: id.into(),
            title: id.into(),
            container_path: PathBuf::from(format!("/tmp/{id}")),
            chapters: Vec::new(),
            added_at: None,
            modified_at: None,
        })
        .collect();
    assert_eq!(
        LibrarySelection::move_selection(Some("a"), LibraryMoveDirection::Right, &items, 2)
            .as_deref(),
        Some("b")
    );
    assert_eq!(
        LibrarySelection::move_selection(Some("a"), LibraryMoveDirection::Down, &items, 2)
            .as_deref(),
        Some("c")
    );
    assert_eq!(
        LibrarySelection::move_selection(Some("d"), LibraryMoveDirection::Up, &items, 2).as_deref(),
        Some("b")
    );
    let sorted = LibraryOrdering::sorted(
        &items,
        LibrarySort::Name,
        Some(LibrarySortOrder::Descending),
        &HashMap::new(),
    );
    assert_eq!(sorted[0].id, "e");

    let chapters: Vec<ChapterItem> = (1..=85)
        .map(|i| ChapterItem {
            id: format!("c{i}"),
            title: format!("Chapter {i}"),
            container_path: PathBuf::from(format!("/tmp/c{i}")),
            pages: Vec::new(),
        })
        .collect();
    let groups = ChapterMenu::groups(&chapters);
    assert_eq!(groups.len(), 3);
    assert_eq!(groups[0].lower_bound, 1);
    assert_eq!(groups[0].upper_bound, 40);
    assert_eq!(groups[2].lower_bound, 81);
    assert_eq!(groups[2].upper_bound, 85);

    let filtered = ChapterIndex::entries(&chapters, "chapter 85");
    assert_eq!(filtered.len(), 1);
    assert_eq!(filtered[0].index, 84);
}

// MARK: - Archives, Images, PDFs

#[test]
fn zip_archive_detection_filtering_and_errors() {
    let dir = TempDir::new("komafold-zip");
    let page = png_bytes(8, 12);
    let data = build_zip(&[
        ("10.png", &page, false),
        ("2.png", &page, true),
        ("__MACOSX/._1.png", &page, false),
        (".hidden/secret.png", &page, false),
        ("../escape.png", &page, false),
        ("notes.txt", b"hello", false),
    ]);
    let cbr_path = dir.path().join("spoofed.cbr");
    fs::write(&cbr_path, &data).unwrap();
    assert_eq!(
        ArchiveFormat::detect(&cbr_path).unwrap(),
        ComicArchiveFormat::Zip
    );

    let listing = ArchiveListing::image_entries(&cbr_path).unwrap();
    assert_eq!(listing, vec!["2.png", "10.png"]);

    assert_eq!(
        ZipArchiveReader::read_entry(&cbr_path, "2.png").unwrap(),
        page
    );
    assert!(matches!(
        ZipArchiveReader::read_entry(&cbr_path, "missing.png"),
        Err(ArchiveError::EntryMissing(_, _))
    ));

    let fake_path = dir.path().join("fake.cbz");
    fs::write(&fake_path, b"not an archive").unwrap();
    assert!(matches!(
        ArchiveFormat::detect(&fake_path),
        Err(ArchiveError::NotAnArchive(_))
    ));

    let rar_path = dir.path().join("broken.cbr");
    let mut rar_bytes = vec![0x52, 0x61, 0x72, 0x21, 0x1A, 0x07, 0x00];
    rar_bytes.resize(40, 0);
    fs::write(&rar_path, rar_bytes).unwrap();
    assert_eq!(
        ArchiveFormat::detect(&rar_path).unwrap(),
        ComicArchiveFormat::Rar
    );
}

#[test]
fn native_image_and_pdf_decoding() {
    let dir = TempDir::new("komafold-media");
    let img_path = dir.path().join("sample.png");
    let raw = png_bytes(120, 180);
    fs::write(&img_path, &raw).unwrap();

    let sz = native::pixel_size_path(&img_path).expect("pixel size");
    assert_eq!(sz, [120.0, 180.0]);

    let (w, h, rgba) = native::decode_path(&img_path).expect("decode rgba");
    assert_eq!((w, h), (120, 180));
    assert_eq!(rgba.len(), 120 * 180 * 4);

    let (tw, th, _) = native::thumbnail_path(&img_path, 64).expect("thumb");
    assert!(tw <= 64 && th <= 64);

    let pdf_path = dir.path().join("sample.pdf");
    fs::write(&pdf_path, minimal_pdf_bytes()).unwrap();
    assert_eq!(native::pdf_page_count(&pdf_path), 1);
    let pdf_sz = native::pdf_page_size(&pdf_path, 0).expect("pdf page size");
    assert!((pdf_sz[0] - 200.0).abs() < 1.0 && (pdf_sz[1] - 300.0).abs() < 1.0);
    let (pw, ph, p_rgba) =
        native::pdf_page_image(&pdf_path, 0, PageRenderQuality::Standard).expect("pdf render");
    assert!(pw > 0 && ph > 0 && !p_rgba.is_empty());
}

// MARK: - Persistence & Migration

#[test]
fn persistence_backup_quarantine_and_v1_migration() {
    let dir = TempDir::new("komafold-persist");
    let store = StateStore::new(dir.path().to_path_buf());
    assert!(store.load().is_none());

    let make_state = |name: &str| -> LibraryState {
        let id = Uuid::new_v4();
        LibraryState {
            version: 2,
            collections: vec![StoredCollection {
                id,
                name: name.into(),
                path: format!("/tmp/{name}"),
                bookmark: None,
                last_manga_id: None,
            }],
            selected_collection_id: Some(id),
            progress: HashMap::new(),
            updated_at: chrono::Utc::now(),
        }
    };

    store.write(&make_state("First")).unwrap();
    store.write(&make_state("Second")).unwrap();
    assert_eq!(store.load().unwrap().collections[0].name, "Second");

    fs::remove_file(store.state_path()).unwrap();
    let restored = store.load().unwrap();
    assert_eq!(restored.collections[0].name, "First");
    assert!(store.state_path().exists());

    fs::write(store.state_path(), b"corrupt json").unwrap();
    store.write(&make_state("Good")).unwrap();
    store.write(&make_state("Newer")).unwrap();
    fs::write(store.state_path(), b"broken").unwrap();
    let recovered = store.load().unwrap();
    assert_eq!(recovered.collections[0].name, "Good");

    let quarantined_count = fs::read_dir(dir.path())
        .unwrap()
        .filter_map(|e| e.ok())
        .filter(|e| {
            e.file_name()
                .to_string_lossy()
                .starts_with("state.json.corrupt-")
        })
        .count();
    assert_eq!(quarantined_count, 1);

    let legacy_json = serde_json::json!({
        "version": 1,
        "projectPath": "/tmp/MangaDemo",
        "lastMangaID": "Berserk",
        "progress": {
            "Berserk": {
                "lastChapterID": "Berserk/Vol. 01",
                "updatedAt": "2023-11-14T22:13:20Z",
                "chapters": {
                    "Berserk/Vol. 01": {
                        "pageIndex": 4,
                        "isCompleted": false,
                        "updatedAt": "2023-11-14T22:13:20Z"
                    }
                }
            }
        }
    });
    let legacy_bytes = serde_json::to_vec(&legacy_json).unwrap();
    let migrated = StateStore::decode(&legacy_bytes).expect("migrates v1");
    assert_eq!(migrated.version, 2);
    assert_eq!(migrated.collections.len(), 1);
    let rec = &migrated.collections[0];
    assert_eq!(rec.name, "MangaDemo");
    assert_eq!(rec.last_manga_id.as_deref(), Some("Berserk"));
    let round_trip = StateStore::encode(&migrated).unwrap();
    let decoded2 = StateStore::decode(&round_trip).unwrap();
    assert_eq!(decoded2.collections[0].id, rec.id);
}

// MARK: - Concurrency, Watcher & Reader Logic

#[test]
fn scan_generation_and_watcher_filtering() {
    let scan_gen = ScanGeneration::new();
    let col = Uuid::new_v4();
    let g1 = scan_gen.begin(col);
    assert!(scan_gen.is_current(col, g1));
    let g2 = scan_gen.begin(col);
    assert!(!scan_gen.is_current(col, g1));
    assert!(scan_gen.is_current(col, g2));
    scan_gen.invalidate(col);
    assert!(!scan_gen.is_current(col, g2));

    let created = EventKind::Create(CreateKind::File);
    let removed = EventKind::Remove(RemoveKind::File);
    let renamed = EventKind::Modify(ModifyKind::Name(RenameMode::Any));
    let data_mod = EventKind::Modify(ModifyKind::Data(notify::event::DataChange::Content));

    let ev = |kind: EventKind, p: &str| notify::Event::new(kind).add_path(PathBuf::from(p));
    assert!(ProjectWatcher::is_relevant(&ev(
        created,
        "/Library/Manga/001.jpg"
    )));
    assert!(ProjectWatcher::is_relevant(&ev(
        removed,
        "/Library/Manga/001.jpg"
    )));
    assert!(ProjectWatcher::is_relevant(&ev(
        renamed,
        "/Library/Manga/001.jpg"
    )));
    assert!(!ProjectWatcher::is_relevant(&ev(
        data_mod,
        "/Library/Manga/001.jpg"
    )));
    assert!(!ProjectWatcher::is_relevant(&ev(
        created,
        "/Library/Manga/__MACOSX/._001.jpg"
    )));
    assert!(!ProjectWatcher::is_relevant(&ev(
        created,
        "/Library/Manga/file.crdownload"
    )));
}

#[test]
fn spread_layout_webtoon_and_interaction_logic() {
    let p_portrait = PageSlot::new(PageSource::ImageFile("/tmp/1.jpg".into()), [800.0, 1200.0]);
    let p_wide = PageSlot::new(PageSource::ImageFile("/tmp/w.jpg".into()), [1800.0, 1200.0]);
    let slots = vec![
        p_portrait.clone(),
        p_portrait.clone(),
        p_wide.clone(),
        p_portrait.clone(),
        p_portrait.clone(),
    ];

    let spreads = SpreadBuilder::spreads(&slots, LayoutMode::Spread, true);
    assert_eq!(spreads.len(), 4);
    assert_eq!(spreads[0].page_indices, vec![0]);
    assert_eq!(spreads[1].page_indices, vec![1]);
    assert_eq!(spreads[2].page_indices, vec![2]);
    assert_eq!(spreads[3].page_indices, vec![3, 4]);

    let fit =
        PageLayoutCalculator::layout(&[p_portrait], FitMode::FitHeight, [1200.0, 900.0], 12.0);
    assert!((fit.scale - 0.75).abs() < 0.01);

    let wt_width = WebtoonStripLayout::make(
        &[
            PageSlot::new(PageSource::ImageFile("/tmp/a.png".into()), [1000.0, 2000.0]),
            PageSlot::new(PageSource::ImageFile("/tmp/b.png".into()), [1000.0, 1000.0]),
        ],
        FitMode::FitWidth,
        [1200.0, 800.0],
        1.0,
    );
    assert_eq!(wt_width.strip_width, 1200.0);
    assert_eq!(wt_width.widths, vec![1200.0, 1200.0]);
    assert_eq!(wt_width.heights, vec![2400.0, 1200.0]);
    assert_eq!(wt_width.page_index_containing_y(2399.0), 0);
    assert_eq!(wt_width.page_index_containing_y(2400.0), 1);

    let wt_height = WebtoonStripLayout::make(
        &[
            PageSlot::new(PageSource::ImageFile("/tmp/a.png".into()), [800.0, 1600.0]),
            PageSlot::new(PageSource::ImageFile("/tmp/b.png".into()), [1600.0, 800.0]),
        ],
        FitMode::FitHeight,
        [1200.0, 800.0],
        1.0,
    );
    assert_eq!(wt_height.widths, vec![400.0, 1200.0]);
    assert_eq!(wt_height.heights, vec![800.0, 600.0]);
    assert_eq!(wt_height.strip_width, 1200.0);

    let wt_orig_zoom = WebtoonStripLayout::make(
        &[PageSlot::new(
            PageSource::ImageFile("/tmp/a.png".into()),
            [800.0, 1200.0],
        )],
        FitMode::Original,
        [1200.0, 800.0],
        2.0,
    );
    assert_eq!(wt_orig_zoom.widths, vec![1600.0]);
    assert_eq!(wt_orig_zoom.heights, vec![2400.0]);
    assert_eq!(wt_orig_zoom.strip_width, 1600.0);

    let manga = MangaItem {
        id: "m".into(),
        title: "Manga".into(),
        container_path: PathBuf::from("/tmp/m"),
        chapters: Vec::new(),
        added_at: None,
        modified_at: None,
    };
    let chapter = ChapterItem {
        id: "c".into(),
        title: "Ch1".into(),
        container_path: PathBuf::from("/tmp/m/c"),
        pages: Vec::new(),
    };
    let mut prefs = crate::core::persistence::AppPreferences::default();
    prefs.persistence_enabled = false;
    prefs.layout_mode = LayoutMode::Webtoon;
    prefs.fit_mode = FitMode::FitWidth;
    let mut wt_session = ReadingSession::new(manga, chapter, 0, &prefs, None);
    wt_session.is_loading_chapter = false;
    wt_session.viewport_size = [1000.0, 800.0];
    wt_session.page_slots = vec![
        PageSlot::new(PageSource::ImageFile("/tmp/1.png".into()), [1000.0, 2000.0]),
        PageSlot::new(PageSource::ImageFile("/tmp/2.png".into()), [1000.0, 2000.0]),
    ];
    let z2_scroll = wt_session.webtoon_scroll_for_zoom(1.0, [0.0, 600.0], 2.0, [500.0, 400.0]);
    assert!((z2_scroll[0] - 500.0).abs() < 0.5);
    assert!((z2_scroll[1] - 1600.0).abs() < 0.5);
    assert!(wt_session.fits_horizontally());
    wt_session.zoom = 2.0;
    assert!(wt_session.can_pan());
    assert!(!wt_session.fits_horizontally());

    assert_eq!(
        ReaderInteraction::side_zone(100.0, 900.0),
        ReaderSideZone::Left
    );
    assert_eq!(
        ReaderInteraction::side_zone(450.0, 900.0),
        ReaderSideZone::Middle
    );
    assert_eq!(
        ReaderInteraction::click_action(100.0, 900.0, ReadingDirection::Rtl),
        ReaderClickAction::Next
    );
    assert_eq!(
        ReaderInteraction::click_action(800.0, 900.0, ReadingDirection::Rtl),
        ReaderClickAction::Previous
    );
    assert_eq!(
        ReaderInteraction::scroll_axis(25.0, 4.0),
        ReaderScrollAxis::Horizontal
    );
    assert_eq!(ReaderInteraction::page_index(" 12 ", 20), Some(11));
    assert_eq!(ReaderInteraction::page_index("0", 20), None);
    assert_eq!(ReaderInteraction::page_index("21", 20), None);
}

#[test]
fn reader_shortcuts_and_prefetcher_release_memory() {
    let ev = |key: Key, mods: Mods| KeyEvent { key, mods };

    assert_eq!(
        ReaderShortcuts::command(
            &ev(Key::Left, Mods::default()),
            Some(PhysicalKeyCode::ArrowLeft),
            None,
            LayoutMode::Single,
        ),
        Some(ReaderKeyCommand::PageLeft)
    );
    assert_eq!(
        ReaderShortcuts::command(
            &ev(Key::Down, Mods::default()),
            Some(PhysicalKeyCode::ArrowDown),
            None,
            LayoutMode::Webtoon,
        ),
        None
    );
    assert_eq!(
        ReaderShortcuts::command(
            &ev(Key::Text("w".into()), Mods::default()),
            Some(PhysicalKeyCode::KeyW),
            None,
            LayoutMode::Webtoon,
        ),
        Some(ReaderKeyCommand::Fit(FitMode::FitWidth))
    );
    assert_eq!(
        ReaderShortcuts::command(
            &ev(Key::Text("h".into()), Mods::default()),
            Some(PhysicalKeyCode::KeyH),
            None,
            LayoutMode::Webtoon,
        ),
        Some(ReaderKeyCommand::Fit(FitMode::FitHeight))
    );
    assert_eq!(
        ReaderShortcuts::command(
            &ev(
                Key::Text("?".into()),
                Mods {
                    shift: true,
                    ..Mods::default()
                }
            ),
            Some(PhysicalKeyCode::Digit7),
            None,
            LayoutMode::Single,
        ),
        Some(ReaderKeyCommand::ToggleHelp)
    );
    assert_eq!(
        ReaderShortcuts::command(
            &ev(Key::Function(11), Mods::default()),
            Some(PhysicalKeyCode::F11),
            None,
            LayoutMode::Single,
        ),
        Some(ReaderKeyCommand::ToggleFullScreen)
    );
    #[cfg(not(target_os = "macos"))]
    assert_eq!(
        ReaderShortcuts::command(
            &ev(
                Key::Command('0'),
                Mods {
                    cmd: true,
                    ctrl: true,
                    ..Mods::default()
                }
            ),
            Some(PhysicalKeyCode::Digit0),
            None,
            LayoutMode::Single,
        ),
        Some(ReaderKeyCommand::ResetZoom)
    );
    assert!(
        !crate::core::persistence::StatePersistence::directory()
            .as_os_str()
            .is_empty()
    );
    assert!(!ReaderKeyCommand::PageLeft.allows_key_repeat());
    assert!(ReaderKeyCommand::ZoomIn.allows_key_repeat());

    let dir = TempDir::new("komafold-prefetch");
    let img_path = dir.path().join("page.png");
    fs::write(&img_path, png_bytes(10, 14)).unwrap();
    let src = PageSource::ImageFile(img_path);

    assert_eq!(PageImageLoader::pixel_size(&src), Some([10.0, 14.0]));
    let prefetcher = ImagePrefetcher::shared();
    let (_, st) = prefetcher.request_visible(&src, PageRenderQuality::Standard);
    assert!(matches!(
        st,
        PageImageState::Loading | PageImageState::Ready(_)
    ));
    let before_epoch = prefetcher.current_epoch();
    prefetcher.release_memory();
    assert_eq!(prefetcher.current_epoch(), before_epoch + 1);
}

#[test]
fn headless_rune_scenes_render_and_handle_interactions() {
    let click_key = |rt: &mut Runtime<AppState>, key: &str| {
        let (x, y) = rt
            .find(key)
            .unwrap_or_else(|| panic!("missing element {key}"));
        rt.pointer_move(x, y);
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
    };

    let mut rt = Runtime::new(
        AppState::new(),
        root_view,
        (1280.0, 820.0),
        Env::new(true, 1.0),
    );
    scene_welcome(&mut rt.state);
    rt.invalidate();
    rt.frame(0.0);
    assert!(rt.find("welcome-add-collection").is_some());

    scene_library(&mut rt.state);
    rt.invalidate();
    rt.frame(0.1);
    assert!(rt.find("continue-banner").is_some());
    assert!(rt.find("library-cards-grid").is_some());

    // Filtering reduces visible cards
    rt.state.set_filter(LibraryFilter::Completed);
    rt.invalidate();
    rt.frame(0.2);
    assert_eq!(rt.state.filtered_mangas().len(), 1);
    rt.state.clear_filters();
    rt.invalidate();
    rt.frame(0.25);

    // Reader scene + interactive button clicks for overlays
    scene_reader(&mut rt.state);
    rt.invalidate();
    rt.frame(0.3);
    assert!(rt.find("reader-page-canvas").is_some());
    assert!(rt.find("reader-sidebar").is_some());

    #[cfg(target_os = "macos")]
    {
        let sidebar_rect = rt
            .elements()
            .into_iter()
            .find(|e| e.key.as_deref() == Some("reader-sidebar"))
            .unwrap()
            .rect;
        let lights_rect = rt
            .elements()
            .into_iter()
            .find(|e| e.key.as_deref() == Some("window-traffic-lights"))
            .unwrap()
            .rect;
        assert!(
            lights_rect[0] >= sidebar_rect[0]
                && lights_rect[1] >= sidebar_rect[1]
                && lights_rect[0] + lights_rect[2] <= sidebar_rect[0] + sidebar_rect[2]
                && lights_rect[1] + lights_rect[3] <= sidebar_rect[1] + sidebar_rect[3],
            "traffic lights {lights_rect:?} must sit inside reader sidebar {sidebar_rect:?}"
        );
        assert!((lights_rect[0] - 30.0).abs() < 1.0);
    }

    click_key(&mut rt, "sidebar-help");
    rt.frame(0.4);
    assert!(rt.find("shortcuts-card").is_some());

    click_key(&mut rt, "shortcuts-close");
    rt.frame(0.45);
    assert!(rt.find("shortcuts-card").is_none());

    // Standalone scene checks
    let mut rt_help = Runtime::new(
        AppState::new(),
        root_view,
        (1280.0, 820.0),
        Env::new(true, 1.0),
    );
    scene_help(&mut rt_help.state);
    rt_help.invalidate();
    rt_help.frame(0.0);
    assert!(rt_help.find("shortcuts-card").is_some());

    let mut rt_chap = Runtime::new(
        AppState::new(),
        root_view,
        (1280.0, 820.0),
        Env::new(true, 1.0),
    );
    scene_chapters(&mut rt_chap.state);
    rt_chap.invalidate();
    rt_chap.frame(0.0);
    assert!(rt_chap.find("chapter-picker-card").is_some());

    click_key(&mut rt_chap, "chapter-picker-close");
    rt_chap.frame(0.1);
    assert!(rt_chap.find("chapter-picker-card").is_none());

    // Closing reader restores library via UI Back button
    rt.state.reading.as_mut().unwrap().chrome.is_side_visible = true;
    rt.invalidate();
    rt.frame(0.5);
    click_key(&mut rt, "reader-back");
    rt.frame(0.6);
    assert!(rt.state.reading.is_none());
    assert!(rt.find("library-cards-grid").is_some());

    // Webtoon mode supports fit modes (FitHeight / FitWidth / Original) and live zoom scaling
    scene_reader(&mut rt.state);
    rt.invalidate();
    rt.frame(0.7);
    click_key(&mut rt, "mode-Webtoon");
    rt.frame(0.75);
    assert!(rt.find("webtoon-scroll").is_some());

    click_key(&mut rt, "fit-FitHeight");
    rt.frame(0.8);
    let page_h_fit = rt
        .elements()
        .into_iter()
        .find(|e| e.key.as_deref() == Some("webtoon-page-0"))
        .expect("webtoon-page-0 in FitHeight")
        .rect;
    assert!(
        page_h_fit[3] <= 820.5 && page_h_fit[2] < 1280.0,
        "unexpected FitHeight rect: {page_h_fit:?}, fit_mode={:?}, vp={:?}",
        rt.state.reading.as_ref().unwrap().fit_mode,
        rt.state.reading.as_ref().unwrap().viewport_size,
    );

    click_key(&mut rt, "fit-FitWidth");
    rt.frame(0.85);
    let page_w_fit = rt
        .elements()
        .into_iter()
        .find(|e| e.key.as_deref() == Some("webtoon-page-0"))
        .expect("webtoon-page-0 in FitWidth")
        .rect;
    assert!((page_w_fit[2] - 1280.0).abs() < 1.0);
    assert!(page_w_fit[3] > 1800.0);

    click_key(&mut rt, "sidebar-zoom-in");
    for _ in 0..4 {
        rt.frame(0.1);
        rt.update(|s, tx| {
            let clock = tx.clock();
            s.poll(clock, tx);
        });
    }
    rt.frame(0.05);
    let page_zoomed = rt
        .elements()
        .into_iter()
        .find(|e| e.key.as_deref() == Some("webtoon-page-0"))
        .expect("webtoon-page-0 zoomed")
        .rect;
    assert!(rt.state.reading.as_ref().unwrap().zoom > 1.2);
    assert!(page_zoomed[2] > page_w_fit[2] + 100.0);
    assert!(page_zoomed[3] > page_w_fit[3] + 100.0);

    click_key(&mut rt, "fit-FitHeight");
    rt.frame(0.05);
    let page_h_again = rt
        .elements()
        .into_iter()
        .find(|e| e.key.as_deref() == Some("webtoon-page-0"))
        .expect("webtoon-page-0 back in FitHeight")
        .rect;
    assert!((rt.state.reading.as_ref().unwrap().zoom - 1.0).abs() < 0.001);
    assert!(page_h_again[3] <= 820.5 && page_h_again[2] < 1280.0);

    let _ = ReadingSession::new;
    let _ = WebtoonSeekRequest { id: 0, page: 0 };
}

fn new_app_runtime(size: (f32, f32)) -> Runtime<AppState> {
    let mut state = AppState::new();
    state.persistence_enabled = false;
    state.prefs = crate::core::persistence::AppPreferences::default();
    state.prefs.persistence_enabled = false;
    let mut rt = Runtime::new(state, root_view, size, Env::new(true, 1.0));
    rt.poll = Some(|s, clock, tx| s.poll(clock, tx));
    rt.on_key = Some(handle_key);
    rt
}

fn pump_frames(rt: &mut Runtime<AppState>, count: usize, dt: f64) {
    for _ in 0..count {
        rt.frame(dt);
    }
}

fn click_element(rt: &mut Runtime<AppState>, key: &str) {
    let (x, y) = rt
        .find(key)
        .unwrap_or_else(|| panic!("missing element {key}"));
    rt.pointer_move(x, y);
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(1.0 / 60.0);
}

#[test]
fn e2e_library_bootstrap_scan_sort_filter_search_keyboard_and_progress() {
    let dir = TempDir::new("komafold-e2e-lib");

    // Create manga folder with hidden & temp download files that must be ignored
    let alpha_ch1 = dir.path().join("Alpha").join("Ch 01");
    let alpha_ch2 = dir.path().join("Alpha").join("Ch 02");
    fs::create_dir_all(&alpha_ch1).unwrap();
    fs::create_dir_all(&alpha_ch2).unwrap();
    let img = png_bytes(100, 140);
    for i in 1..=4 {
        fs::write(alpha_ch1.join(format!("{i:02}.png")), &img).unwrap();
    }
    for i in 1..=2 {
        fs::write(alpha_ch2.join(format!("{i:02}.png")), &img).unwrap();
    }
    fs::write(alpha_ch1.join(".hidden.png"), &img).unwrap();
    fs::write(alpha_ch1.join("page.crdownload"), &img).unwrap();

    // Standalone CBZ and PDF
    let zip_data = build_zip(&[
        ("1.png", &img, false),
        ("2.png", &img, true),
        ("3.png", &img, false),
    ]);
    fs::write(dir.path().join("Beta.cbz"), zip_data).unwrap();
    fs::write(dir.path().join("Gamma.pdf"), minimal_pdf_bytes()).unwrap();

    // 1. Missing --project path reports error modal and Esc closes it
    let mut rt = new_app_runtime((1280.0, 820.0));
    rt.state.bootstrap(&["--project".into()]);
    rt.invalidate();
    rt.frame(0.0);
    assert!(
        rt.find("error-card").is_some(),
        "missing --project value shows error modal"
    );
    rt.key(KeyEvent {
        key: Key::Escape,
        mods: Mods::default(),
    });
    rt.frame(1.0 / 60.0);
    assert!(rt.find("error-card").is_none(), "Esc closes error modal");

    // 2. Real --project bootstrap + background scan
    let mut rt = new_app_runtime((1280.0, 820.0));
    rt.state.bootstrap(&[
        "--project".into(),
        dir.path().to_string_lossy().into_owned(),
    ]);
    for _ in 0..80 {
        std::thread::sleep(std::time::Duration::from_millis(10));
        rt.frame(1.0 / 60.0);
        if !rt.state.is_scanning() {
            break;
        }
    }
    rt.frame(1.0 / 60.0);
    assert!(!rt.state.is_scanning());
    assert_eq!(rt.state.mangas().len(), 3);
    assert!(rt.find("card-Alpha").is_some());
    assert!(rt.find("card-Beta.cbz").is_some());
    assert!(rt.find("card-Gamma.pdf").is_some());

    let alpha = rt
        .state
        .mangas()
        .iter()
        .find(|m| m.title == "Alpha")
        .unwrap()
        .clone();
    assert_eq!(alpha.page_count(), 6);

    // 3. Cmd+F focuses search, typing filters cards, clear restores
    rt.key(KeyEvent {
        key: Key::Command('f'),
        mods: Mods {
            cmd: true,
            ..Mods::default()
        },
    });
    rt.frame(1.0 / 60.0);
    assert!(rt.state.is_library_search_focused);
    rt.state.search_edit.text = "Beta".into();
    rt.invalidate();
    rt.frame(1.0 / 60.0);
    assert_eq!(rt.state.filtered_mangas().len(), 1);
    assert!(rt.find("card-Beta.cbz").is_some());
    assert!(rt.find("card-Alpha").is_none());

    click_element(&mut rt, "search-clear");
    assert_eq!(rt.state.filtered_mangas().len(), 3);

    // 4. Sort by PageCount descending puts Alpha (6p) first, Gamma.pdf (1p) last
    rt.state.select_sort(LibrarySort::PageCount);
    rt.invalidate();
    rt.frame(1.0 / 60.0);
    let ordered_ids: Vec<String> = rt
        .state
        .filtered_mangas()
        .into_iter()
        .map(|m| m.id)
        .collect();
    assert_eq!(ordered_ids, vec!["Alpha", "Beta.cbz", "Gamma.pdf"]);

    // 5. Keyboard selection + Enter opens selected manga in reader
    rt.state.is_library_search_focused = false;
    rt.key(KeyEvent {
        key: Key::Right,
        mods: Mods::default(),
    });
    rt.frame(1.0 / 60.0);
    assert_eq!(rt.state.selected_manga_id.as_deref(), Some("Alpha"));

    rt.key(KeyEvent {
        key: Key::Right,
        mods: Mods::default(),
    });
    rt.frame(1.0 / 60.0);
    assert_eq!(rt.state.selected_manga_id.as_deref(), Some("Beta.cbz"));

    rt.key(KeyEvent {
        key: Key::Enter,
        mods: Mods::default(),
    });
    for _ in 0..40 {
        std::thread::sleep(std::time::Duration::from_millis(10));
        rt.frame(1.0 / 60.0);
        if rt
            .state
            .reading
            .as_ref()
            .is_some_and(|r| !r.is_loading_chapter)
        {
            break;
        }
    }
    assert_eq!(
        rt.state.reading.as_ref().map(|r| r.manga.title.as_str()),
        Some("Beta")
    );
    assert!(rt.find("reader-page-canvas").is_some());

    // Close reader via Esc -> Continue banner appears -> Mark unread removes progress cleanly
    rt.key(KeyEvent {
        key: Key::Escape,
        mods: Mods::default(),
    });
    rt.frame(1.0 / 60.0);
    assert!(rt.state.reading.is_none());
    assert!(rt.find("continue-banner").is_some());

    let beta = rt
        .state
        .mangas()
        .iter()
        .find(|m| m.title == "Beta")
        .unwrap()
        .clone();
    rt.update(|s, tx| s.set_manga_read(&beta, false, tx));
    rt.frame(1.0 / 60.0);
    assert!(rt.state.continue_target().is_none());
    assert!(rt.find("continue-banner").is_none());

    // 6. Deleting collection directory on disk -> refresh marks unavailable
    fs::remove_dir_all(dir.path()).unwrap();
    rt.state.refresh();
    for _ in 0..40 {
        std::thread::sleep(std::time::Duration::from_millis(10));
        rt.frame(1.0 / 60.0);
        if !rt.state.is_scanning() {
            break;
        }
    }
    rt.frame(1.0 / 60.0);
    assert!(!rt.state.selected_collection().unwrap().is_available);
    assert!(rt.find("library-unavailable").is_some());
}

#[test]
fn e2e_reader_single_spread_pan_wheel_zoom_chapter_transition_and_modals() {
    let dir = TempDir::new("komafold-e2e-reader");
    let ch1_dir = dir.path().join("Solo").join("Ch 01");
    let ch2_dir = dir.path().join("Solo").join("Ch 02");
    fs::create_dir_all(&ch1_dir).unwrap();
    fs::create_dir_all(&ch2_dir).unwrap();

    // Tall 1000x2000 pages so FitWidth overflows vertically (2560px tall in 1280x820)
    let tall = png_bytes(1000, 2000);
    for i in 1..=3 {
        fs::write(ch1_dir.join(format!("{i:02}.png")), &tall).unwrap();
    }
    for i in 1..=2 {
        fs::write(ch2_dir.join(format!("{i:02}.png")), &tall).unwrap();
    }

    let mut rt = new_app_runtime((1280.0, 820.0));
    rt.state.prefs.layout_mode = LayoutMode::Single;
    rt.state.prefs.fit_mode = FitMode::FitHeight;
    rt.state.prefs.direction = ReadingDirection::Ltr;
    rt.state.add_collections(&[dir.path().to_path_buf()]);
    for _ in 0..60 {
        std::thread::sleep(std::time::Duration::from_millis(10));
        rt.frame(1.0 / 60.0);
        if !rt.state.is_scanning() {
            break;
        }
    }
    let manga = rt.state.mangas()[0].clone();
    rt.state.open_reader(manga, None, Some(0), false);
    for _ in 0..60 {
        std::thread::sleep(std::time::Duration::from_millis(10));
        rt.frame(1.0 / 60.0);
        if rt
            .state
            .reading
            .as_ref()
            .is_some_and(|r| !r.is_loading_chapter)
        {
            break;
        }
    }
    rt.frame(1.0 / 60.0);
    assert_eq!(rt.state.reading.as_ref().unwrap().current_page_index, 0);

    // 1. Space advances page in FitHeight (when page fits viewport)
    rt.key(KeyEvent {
        key: Key::Text(" ".into()),
        mods: Mods::default(),
    });
    rt.frame(1.0 / 60.0);
    assert_eq!(
        rt.state.reading.as_ref().unwrap().current_page_index,
        1,
        "Space should advance page in FitHeight"
    );

    // 2. Discrete mouse wheel (precise=false, no Ended phase) advances across multiple notches
    for expected in [2usize] {
        std::thread::sleep(std::time::Duration::from_millis(120));
        rt.wheel_event(
            WheelEvent::new(0.0, -40.0)
                .at(640.0, 410.0)
                .phase(GesturePhase::Moved)
                .precise(false),
        );
        rt.frame(1.0 / 60.0);
        assert_eq!(
            rt.state.reading.as_ref().unwrap().current_page_index,
            expected,
            "discrete mouse wheel should advance to page {expected}"
        );
    }

    // 3. Last page of Ch 01 -> Space/Right auto-advances to Ch 02; Left on page 0 retreats to Ch 01 last page
    rt.key(KeyEvent {
        key: Key::Right,
        mods: Mods::default(),
    });
    for _ in 0..60 {
        std::thread::sleep(std::time::Duration::from_millis(10));
        rt.frame(1.0 / 60.0);
        if rt
            .state
            .reading
            .as_ref()
            .is_some_and(|r| !r.is_loading_chapter && r.chapter.title == "Ch 02")
        {
            break;
        }
    }
    assert_eq!(rt.state.reading.as_ref().unwrap().chapter.title, "Ch 02");
    assert_eq!(rt.state.reading.as_ref().unwrap().current_page_index, 0);
    assert!(rt.state.reading.as_ref().unwrap().toast.is_some());

    rt.key(KeyEvent {
        key: Key::Left,
        mods: Mods::default(),
    });
    for _ in 0..60 {
        std::thread::sleep(std::time::Duration::from_millis(10));
        rt.frame(1.0 / 60.0);
        if rt
            .state
            .reading
            .as_ref()
            .is_some_and(|r| !r.is_loading_chapter && r.chapter.title == "Ch 01")
        {
            break;
        }
    }
    assert_eq!(rt.state.reading.as_ref().unwrap().chapter.title, "Ch 01");
    assert_eq!(rt.state.reading.as_ref().unwrap().current_page_index, 2);

    // 4. FitWidth on tall 1000x2000 page: starts at top, can pan all the way to bottom
    rt.key(KeyEvent {
        key: Key::Text("w".into()),
        mods: Mods::default(),
    });
    rt.frame(1.0 / 60.0);
    {
        let r = rt.state.reading.as_ref().unwrap();
        assert_eq!(r.fit_mode, FitMode::FitWidth);
        assert!(r.can_pan(), "tall FitWidth page must allow panning");
        assert!(
            r.pan[1] > 800.0,
            "initial FitWidth pan[1] should start at top (+max_y), got {:?}",
            r.pan
        );
    }
    // Wheel down moves content up toward -max_y so the bottom edge becomes visible
    rt.wheel_event(
        WheelEvent::new(0.0, -3000.0)
            .at(640.0, 410.0)
            .phase(GesturePhase::Moved)
            .precise(true),
    );
    rt.frame(1.0 / 60.0);
    {
        let r = rt.state.reading.as_ref().unwrap();
        assert_eq!(
            r.current_page_index, 2,
            "panning FitWidth should stay on page"
        );
        assert!(
            r.pan[1] < -800.0,
            "FitWidth should pan all the way to bottom (-max_y), got {:?}",
            r.pan
        );
    }

    // 5. Cmd+Wheel zoom: positive dy zooms IN, negative dy zooms OUT
    rt.key(KeyEvent {
        key: Key::Text("h".into()),
        mods: Mods::default(),
    });
    rt.frame(1.0 / 60.0);
    rt.wheel_event(
        WheelEvent::new(0.0, 50.0)
            .at(640.0, 410.0)
            .mods(Mods {
                cmd: true,
                ..Mods::default()
            })
            .precise(true),
    );
    rt.frame(1.0 / 60.0);
    let zoomed_in = rt.state.reading.as_ref().unwrap().zoom;
    assert!(
        zoomed_in > 1.2,
        "Cmd + scroll up should zoom IN, got {zoomed_in}"
    );

    // Space while zoomed in stops at bottom edge instead of flipping page
    let page_before_space = rt.state.reading.as_ref().unwrap().current_page_index;
    for _ in 0..5 {
        rt.key(KeyEvent {
            key: Key::Text(" ".into()),
            mods: Mods::default(),
        });
        rt.frame(1.0 / 60.0);
    }
    assert_eq!(
        rt.state.reading.as_ref().unwrap().current_page_index,
        page_before_space,
        "Space while zoomed must not flip page"
    );

    rt.wheel_event(
        WheelEvent::new(0.0, -80.0)
            .at(640.0, 410.0)
            .mods(Mods {
                cmd: true,
                ..Mods::default()
            })
            .precise(true),
    );
    rt.frame(1.0 / 60.0);
    assert!(
        rt.state.reading.as_ref().unwrap().zoom < zoomed_in,
        "Cmd + scroll down should zoom OUT"
    );

    // 6. Double-click on side zone does not zoom; double-click on middle zone smart-zooms
    rt.update(|s, tx| {
        if let Some(r) = &mut s.reading {
            r.reset_zoom(false, tx);
        }
    });
    rt.frame(1.0 / 60.0);
    rt.pointer_move(60.0, 410.0);
    rt.pointer_down(60.0, 410.0);
    rt.pointer_up(60.0, 410.0);
    rt.pointer_down(60.0, 410.0);
    rt.pointer_up(60.0, 410.0);
    pump_frames(&mut rt, 5, 0.1);
    assert!(
        (rt.state.reading.as_ref().unwrap().zoom - 1.0).abs() < 0.01,
        "rapid double-click on side zone must not zoom"
    );

    // 7. About modal Esc while in reader closes About without closing reader
    rt.state.about_open = true;
    rt.invalidate();
    rt.frame(1.0 / 60.0);
    assert!(rt.find("about-card").is_some());
    rt.key(KeyEvent {
        key: Key::Escape,
        mods: Mods::default(),
    });
    rt.frame(1.0 / 60.0);
    assert!(!rt.state.about_open);
    assert!(
        rt.state.reading.is_some(),
        "Esc on About modal must not close reader"
    );

    // 8. Chapter picker search + Enter switches chapter; Page Entry G jumps to page
    rt.key(KeyEvent {
        key: Key::Text("l".into()),
        mods: Mods::default(),
    });
    rt.frame(1.0 / 60.0);
    assert!(rt.find("chapter-picker-card").is_some());
    rt.state.reading.as_mut().unwrap().chapter_query_edit.text = "Ch 02".into();
    rt.invalidate();
    rt.frame(1.0 / 60.0);
    rt.key(KeyEvent {
        key: Key::Enter,
        mods: Mods::default(),
    });
    for _ in 0..60 {
        std::thread::sleep(std::time::Duration::from_millis(10));
        rt.frame(1.0 / 60.0);
        if rt
            .state
            .reading
            .as_ref()
            .is_some_and(|r| !r.is_loading_chapter && r.chapter.title == "Ch 02")
        {
            break;
        }
    }
    assert_eq!(rt.state.reading.as_ref().unwrap().chapter.title, "Ch 02");
    assert!(!rt.state.reading.as_ref().unwrap().is_chapter_picker_visible);

    rt.key(KeyEvent {
        key: Key::Text("g".into()),
        mods: Mods::default(),
    });
    rt.frame(1.0 / 60.0);
    assert!(rt.find("page-entry-card").is_some());
    rt.state.reading.as_mut().unwrap().page_entry_edit.text = "2".into();
    rt.invalidate();
    rt.frame(1.0 / 60.0);
    rt.key(KeyEvent {
        key: Key::Enter,
        mods: Mods::default(),
    });
    rt.frame(1.0 / 60.0);
    assert_eq!(rt.state.reading.as_ref().unwrap().current_page_index, 1);

    // 9. Reader sidebar opens reliably from left edge (within 20pt), stays alive inside 280pt,
    //    auto-hides after 420ms outside, and toggles via Cmd+\
    rt.state.reading.as_mut().unwrap().chrome.hide_all();
    rt.invalidate();
    rt.frame(1.0 / 60.0);
    assert!(!rt.state.reading.as_ref().unwrap().chrome.is_side_visible);

    rt.pointer_move(14.0, 300.0);
    rt.frame(1.0 / 60.0);
    assert!(
        rt.state.reading.as_ref().unwrap().chrome.is_side_visible,
        "moving pointer within 20pt left edge must reveal sidebar"
    );

    rt.pointer_move(160.0, 300.0);
    rt.frame(1.0 / 60.0);
    assert!(
        rt.state.reading.as_ref().unwrap().chrome.is_side_visible,
        "sidebar must stay open inside 280pt keep-alive zone"
    );

    rt.pointer_move(500.0, 300.0);
    rt.frame(1.0 / 60.0);
    assert!(rt.state.reading.as_ref().unwrap().chrome.is_side_visible);
    std::thread::sleep(std::time::Duration::from_millis(450));
    rt.frame(0.5);
    assert!(
        !rt.state.reading.as_ref().unwrap().chrome.is_side_visible,
        "sidebar must auto-hide after leaving keep-alive zone"
    );

    rt.key(KeyEvent {
        key: Key::Command('\\'),
        mods: Mods {
            cmd: true,
            ..Mods::default()
        },
    });
    rt.frame(1.0 / 60.0);
    assert!(rt.state.reading.as_ref().unwrap().chrome.is_side_visible);
    rt.key(KeyEvent {
        key: Key::Command('\\'),
        mods: Mods {
            cmd: true,
            ..Mods::default()
        },
    });
    rt.frame(1.0 / 60.0);
    assert!(!rt.state.reading.as_ref().unwrap().chrome.is_side_visible);

    // 10. Truncated long manga & chapter titles expose full title tooltip on hover
    let long_title = "Very Long Manga Title That Truncates In Reader Sidebar And Cards";
    let long_chapter = "Very Long Chapter Title That Truncates Inside Chapter Picker Button";
    rt.state.reading.as_mut().unwrap().manga.title = long_title.into();
    rt.state.reading.as_mut().unwrap().chapter.title = long_chapter.into();
    rt.state.reading.as_mut().unwrap().chrome.is_side_visible = true;
    rt.invalidate();
    rt.frame(1.0 / 60.0);
    pump_frames(&mut rt, 4, 1.0 / 60.0);
    let manga_el = rt
        .elements()
        .into_iter()
        .find(|e| e.key.as_deref() == Some("reader-sidebar-manga-title"))
        .expect("reader-sidebar-manga-title present");
    let chapter_el = rt
        .elements()
        .into_iter()
        .find(|e| e.key.as_deref() == Some("reader-sidebar-chapter-title"))
        .expect("reader-sidebar-chapter-title present");
    assert_eq!(manga_el.help.as_deref(), Some(long_title));
    assert!(
        manga_el.text_cut,
        "manga title must report text_cut=true, rect={:?}",
        manga_el.rect
    );
    assert_eq!(chapter_el.help.as_deref(), Some(long_chapter));
    assert!(
        chapter_el.text_cut,
        "chapter title must report text_cut=true, rect={:?}",
        chapter_el.rect
    );

    let mx = manga_el.rect[0] + manga_el.rect[2] * 0.5;
    let my = manga_el.rect[1] + manga_el.rect[3] * 0.5;
    rt.pointer_move(mx, my);
    rt.frame(0.0);
    rt.frame(0.25);
    assert_eq!(
        rt.help_tooltip().map(|(t, _)| t.to_owned()),
        Some(long_title.to_string()),
        "hovering truncated manga title must show full title tooltip within 0.25s"
    );

    let cx_pt = chapter_el.rect[0] + chapter_el.rect[2] * 0.5;
    let cy_pt = chapter_el.rect[1] + chapter_el.rect[3] * 0.5;
    rt.pointer_move(cx_pt, cy_pt);
    rt.frame(0.0);
    rt.frame(0.25);
    assert_eq!(
        rt.help_tooltip().map(|(t, _)| t.to_owned()),
        Some(long_chapter.to_string()),
        "hovering truncated chapter title must show full chapter tooltip within 0.25s"
    );

    // Library card truncated title also shows full title tooltip on hover
    rt.state.close_reader();
    rt.state.collections[0].mangas[0].title = long_title.into();
    let card_key = format!("card-title-{}", rt.state.collections[0].mangas[0].id);
    rt.invalidate();
    pump_frames(&mut rt, 4, 1.0 / 60.0);
    let card_el = rt
        .elements()
        .into_iter()
        .find(|e| e.key.as_deref() == Some(card_key.as_str()))
        .expect("library card title present");
    assert!(
        card_el.text_cut,
        "library card title must report text_cut=true"
    );
    rt.pointer_move(
        card_el.rect[0] + card_el.rect[2] * 0.5,
        card_el.rect[1] + card_el.rect[3] * 0.5,
    );
    rt.frame(0.0);
    rt.frame(0.25);
    assert_eq!(
        rt.help_tooltip().map(|(t, _)| t.to_owned()),
        Some(long_title.to_string()),
        "hovering truncated library card title must show full title tooltip within 0.25s"
    );
}

#[test]
fn e2e_reader_webtoon_seek_scroll_page_tracking_and_zoom() {
    let dir = TempDir::new("komafold-e2e-webtoon");
    let ch_dir = dir.path().join("Tower").join("Ep 01");
    fs::create_dir_all(&ch_dir).unwrap();
    let page_png = png_bytes(1000, 1500);
    for i in 1..=20 {
        fs::write(ch_dir.join(format!("{i:02}.png")), &page_png).unwrap();
    }

    let mut rt = new_app_runtime((1280.0, 820.0));
    rt.state.prefs.layout_mode = LayoutMode::Webtoon;
    rt.state.prefs.fit_mode = FitMode::FitWidth;
    rt.state.add_collections(&[dir.path().to_path_buf()]);
    for _ in 0..60 {
        std::thread::sleep(std::time::Duration::from_millis(10));
        rt.frame(1.0 / 60.0);
        if !rt.state.is_scanning() {
            break;
        }
    }

    // Open directly at page 10 in Webtoon mode: must land at page 10 and NOT reset to 0
    let manga = rt.state.mangas()[0].clone();
    rt.state.open_reader(manga, None, Some(10), false);
    for _ in 0..60 {
        std::thread::sleep(std::time::Duration::from_millis(10));
        rt.frame(1.0 / 60.0);
        if rt
            .state
            .reading
            .as_ref()
            .is_some_and(|r| !r.is_loading_chapter)
        {
            break;
        }
    }
    pump_frames(&mut rt, 5, 1.0 / 60.0);
    assert_eq!(
        rt.state.reading.as_ref().unwrap().current_page_index,
        10,
        "Webtoon resume at page 10 must stay on page 10 after layout settles"
    );
    assert!(
        rt.state.reading.as_ref().unwrap().webtoon_scroll.get()[1] > 15_000.0,
        "webtoon_scroll must jump to page 10 y offset"
    );

    let before_scroll = rt.state.reading.as_ref().unwrap().webtoon_scroll.get();
    // Scroll down via wheel_event: on_drawn_layout_tx on webtoon-strip must advance current_page_index
    rt.wheel_event(
        WheelEvent::new(0.0, -5800.0)
            .at(640.0, 410.0)
            .phase(GesturePhase::Began)
            .precise(true),
    );
    rt.wheel_event(
        WheelEvent::new(0.0, -5800.0)
            .at(640.0, 410.0)
            .phase(GesturePhase::Moved)
            .precise(true),
    );
    rt.wheel_event(
        WheelEvent::new(0.0, 0.0)
            .at(640.0, 410.0)
            .phase(GesturePhase::Ended)
            .precise(true),
    );
    pump_frames(&mut rt, 10, 1.0 / 60.0);
    let after_scroll = rt.state.reading.as_ref().unwrap().current_page_index;
    let after_offset = rt.state.reading.as_ref().unwrap().webtoon_scroll.get();
    let strip_rect = rt
        .elements()
        .into_iter()
        .find(|e| e.key.as_deref() == Some("webtoon-strip"))
        .map(|e| e.rect);
    assert!(
        after_scroll >= 12,
        "scrolling down in Webtoon must update current_page_index via drawn layout, got {after_scroll}, before={before_scroll:?}, after={after_offset:?}, strip={strip_rect:?}"
    );

    // Scroll to very bottom reaches last page (19)
    rt.wheel_event(
        WheelEvent::new(0.0, -30_000.0)
            .at(640.0, 410.0)
            .phase(GesturePhase::Moved)
            .precise(true),
    );
    pump_frames(&mut rt, 6, 1.0 / 60.0);
    assert_eq!(rt.state.reading.as_ref().unwrap().current_page_index, 19);

    // Switch Single -> Webtoon at page 5 preserves page 5
    rt.key(KeyEvent {
        key: Key::Text("1".into()),
        mods: Mods::default(),
    });
    rt.frame(1.0 / 60.0);
    rt.update(|s, tx| s.reading.as_mut().unwrap().go_to_page(5, tx));
    rt.frame(1.0 / 60.0);
    rt.key(KeyEvent {
        key: Key::Text("3".into()),
        mods: Mods::default(),
    });
    pump_frames(&mut rt, 5, 1.0 / 60.0);
    assert_eq!(rt.state.reading.as_ref().unwrap().current_page_index, 5);

    // Drag pan in Webtoon when zoomed
    rt.wheel_event(
        WheelEvent::new(0.0, 60.0)
            .at(640.0, 410.0)
            .mods(Mods {
                cmd: true,
                ..Mods::default()
            })
            .precise(true),
    );
    rt.frame(1.0 / 60.0);
    assert!(rt.state.reading.as_ref().unwrap().zoom > 1.2);
    let before_drag = rt.state.reading.as_ref().unwrap().webtoon_scroll.get();
    rt.pointer_move(640.0, 410.0);
    rt.pointer_down(640.0, 410.0);
    rt.pointer_move(560.0, 310.0);
    rt.pointer_up(560.0, 310.0);
    pump_frames(&mut rt, 3, 1.0 / 60.0);
    let after_drag = rt.state.reading.as_ref().unwrap().webtoon_scroll.get();
    assert!(
        after_drag[0] > before_drag[0] || after_drag[1] > before_drag[1],
        "dragging zoomed webtoon canvas should pan scroll offset: {before_drag:?} -> {after_drag:?}"
    );
}

#[test]
fn e2e_rotated_pdf_and_archive_rar_normalization() {
    // Rotated PDF (/Rotate 90 on 200x300 MediaBox -> upright 300x200)
    let dir = TempDir::new("komafold-e2e-pdf-rot");
    let objects = [
        "1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n",
        "2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n",
        "3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 300] /Rotate 90 >>\nendobj\n",
    ];
    let mut pdf = b"%PDF-1.4\n".to_vec();
    let mut offsets = Vec::new();
    for obj in objects {
        offsets.push(pdf.len());
        pdf.extend_from_slice(obj.as_bytes());
    }
    let xref_pos = pdf.len();
    pdf.extend_from_slice(b"xref\n0 4\n0000000000 65535 f \n");
    for off in offsets {
        pdf.extend_from_slice(format!("{off:010} 00000 n \n").as_bytes());
    }
    pdf.extend_from_slice(
        format!("trailer\n<< /Size 4 /Root 1 0 R >>\nstartxref\n{xref_pos}\n%%EOF\n").as_bytes(),
    );
    let pdf_path = dir.path().join("rotated.pdf");
    fs::write(&pdf_path, pdf).unwrap();

    let sz = native::pdf_page_size(&pdf_path, 0).expect("rotated pdf size");
    assert!((sz[0] - 300.0).abs() < 1.0 && (sz[1] - 200.0).abs() < 1.0);
    let (pw, ph, _) =
        native::pdf_page_image(&pdf_path, 0, PageRenderQuality::Standard).expect("rotated render");
    assert!(
        pw > ph,
        "rendered rotated PDF should be landscape ({pw}x{ph})"
    );

    // ZIP with ./ prefix and backslash normalization
    let page = png_bytes(6, 8);
    let zip_data = build_zip(&[("./02.png", &page, false), ("sub\\01.png", &page, true)]);
    let cbz_path = dir.path().join("norm.cbz");
    fs::write(&cbz_path, zip_data).unwrap();
    let entries = ArchiveListing::image_entries(&cbz_path).unwrap();
    assert_eq!(entries, vec!["sub/01.png", "02.png"]);
    assert_eq!(
        ZipArchiveReader::read_entry(&cbz_path, "sub/01.png").unwrap(),
        page
    );
}

#[test]
fn reader_swipe_momentum_page_turn_animation_and_sidebar_manga_switching() {
    let dir = TempDir::new("komafold-e2e-polish");
    let page_png = png_bytes(800, 1200);
    for (manga_name, count) in [("Alpha", 6), ("Beta", 2)] {
        let manga_dir = dir.path().join(manga_name);
        fs::create_dir_all(&manga_dir).unwrap();
        for i in 1..=count {
            fs::write(manga_dir.join(format!("{i:02}.png")), &page_png).unwrap();
        }
    }

    let mut rt = new_app_runtime((1280.0, 820.0));
    rt.state.prefs.layout_mode = LayoutMode::Single;
    rt.state.prefs.fit_mode = FitMode::FitHeight;
    rt.state.prefs.direction = ReadingDirection::Ltr;
    rt.state.add_collections(&[dir.path().to_path_buf()]);
    for _ in 0..60 {
        std::thread::sleep(std::time::Duration::from_millis(10));
        rt.frame(1.0 / 60.0);
        if !rt.state.is_scanning() {
            break;
        }
    }

    let alpha = rt.state.mangas()[0].clone();
    rt.state.open_reader(alpha, None, Some(0), false);
    for _ in 0..60 {
        std::thread::sleep(std::time::Duration::from_millis(10));
        rt.frame(1.0 / 60.0);
        if rt
            .state
            .reading
            .as_ref()
            .is_some_and(|r| !r.is_loading_chapter)
        {
            break;
        }
    }
    rt.frame(1.0 / 60.0);
    assert_eq!(rt.state.reading.as_ref().unwrap().manga.title, "Alpha");
    assert_eq!(rt.state.reading.as_ref().unwrap().current_page_index, 0);
    assert_eq!(rt.state.reading.as_ref().unwrap().last_turn_forward, None);

    // 1. Directional push helper matches LTR and RTL
    assert!(ReaderInteraction::comes_from_right(
        true,
        ReadingDirection::Ltr
    ));
    assert!(!ReaderInteraction::comes_from_right(
        false,
        ReadingDirection::Ltr
    ));
    assert!(!ReaderInteraction::comes_from_right(
        true,
        ReadingDirection::Rtl
    ));
    assert!(ReaderInteraction::comes_from_right(
        false,
        ReadingDirection::Rtl
    ));

    // 2. Finger-glued swipe tracking: short drag (< 42pt) sticks to fingers with next page peeking, then springs back
    let session_id = rt.state.reading.as_ref().unwrap().id;
    let chapter_id = rt.state.reading.as_ref().unwrap().chapter.id.clone();
    let spread0_key = format!("spread-{session_id}-{chapter_id}-0");
    let spread1_key = format!("spread-{session_id}-{chapter_id}-1");
    rt.wheel_event(
        WheelEvent::new(0.0, 0.0)
            .at(640.0, 410.0)
            .phase(GesturePhase::Began)
            .precise(true),
    );
    // Tiny initial vertical jitter (< 6pt) must not mis-lock the axis to Vertical
    rt.wheel_event(
        WheelEvent::new(-0.5, -0.8)
            .at(640.0, 410.0)
            .phase(GesturePhase::Moved)
            .precise(true),
    );
    rt.wheel_event(
        WheelEvent::new(-37.5, 0.0)
            .at(640.0, 410.0)
            .phase(GesturePhase::Moved)
            .precise(true),
    );
    rt.frame(1.0 / 60.0);
    let dragged_rect = rt
        .presented(&spread0_key)
        .expect("spread 0 presented while dragging")
        .0;
    let peek_rect = rt
        .presented(&spread1_key)
        .expect("spread 1 peeks beside spread 0 while dragging")
        .0;
    assert!(
        dragged_rect[0] < -20.0 && dragged_rect[0] > -50.0,
        "spread must follow fingers while dragging before release, rect={dragged_rect:?}"
    );
    assert!(
        peek_rect[0] > 1200.0 && peek_rect[0] < 1280.0,
        "next spread must peek at vp_w + gap + drag_x, peek_rect={peek_rect:?}"
    );
    assert_eq!(rt.state.reading.as_ref().unwrap().current_page_index, 0);

    rt.wheel_event(
        WheelEvent::new(0.0, 0.0)
            .at(640.0, 410.0)
            .phase(GesturePhase::Ended)
            .precise(true),
    );
    pump_frames(&mut rt, 25, 0.02);
    let rebound_rect = rt
        .presented(&spread0_key)
        .expect("spread 0 rebounds after cancelled swipe")
        .0;
    assert!(
        rebound_rect[0].abs() < 1.0,
        "cancelled swipe must spring back to x=0, rect={rebound_rect:?}"
    );
    assert_eq!(rt.state.reading.as_ref().unwrap().current_page_index, 0);

    // 3. Single fast trackpad swipe with heavy momentum turns ONLY 1 page (never 2-3)
    rt.wheel_event(
        WheelEvent::new(0.0, 0.0)
            .at(640.0, 410.0)
            .phase(GesturePhase::Began)
            .precise(true),
    );
    for dx in [-24.0, -45.0, -52.0, -40.0] {
        rt.wheel_event(
            WheelEvent::new(dx, -2.0)
                .at(640.0, 410.0)
                .phase(GesturePhase::Moved)
                .precise(true),
        );
    }
    rt.wheel_event(
        WheelEvent::new(0.0, 0.0)
            .at(640.0, 410.0)
            .phase(GesturePhase::Ended)
            .precise(true),
    );
    // Momentum tail immediately following lift must not flip additional pages
    rt.wheel_event(
        WheelEvent::new(-38.0, 0.0)
            .at(640.0, 410.0)
            .phase(GesturePhase::Began)
            .momentum(true)
            .precise(true),
    );
    for dx in [-48.0, -36.0, -28.0] {
        rt.wheel_event(
            WheelEvent::new(dx, 0.0)
                .at(640.0, 410.0)
                .phase(GesturePhase::Moved)
                .momentum(true)
                .precise(true),
        );
    }
    rt.wheel_event(
        WheelEvent::new(0.0, 0.0)
            .at(640.0, 410.0)
            .phase(GesturePhase::Ended)
            .momentum(true)
            .precise(true),
    );
    rt.frame(1.0 / 60.0);
    assert_eq!(
        rt.state.reading.as_ref().unwrap().current_page_index,
        1,
        "one swipe + momentum must advance exactly 1 page"
    );
    assert_eq!(
        rt.state.reading.as_ref().unwrap().last_turn_forward,
        Some(true)
    );

    // Mid-turn animation: the new spread slides in from the right (x > 0) and settles at x = 0
    let spread_key = format!("spread-{session_id}-{chapter_id}-1");
    rt.frame(0.04);
    let mid_turn_rect = rt
        .presented(&spread_key)
        .expect("entering spread is presented")
        .0;
    assert!(
        mid_turn_rect[0] > 10.0,
        "entering spread should still be sliding in from right at 0.04s, rect={mid_turn_rect:?}"
    );
    pump_frames(&mut rt, 15, 0.02);
    let settled_rect = rt
        .presented(&spread_key)
        .expect("settled spread is presented")
        .0;
    assert!(
        settled_rect[0].abs() < 1.0,
        "entering spread should settle at x=0, rect={settled_rect:?}"
    );

    // 4. Light quick flick (< 42pt before lift, completed by momentum) turns exactly 1 page
    rt.wheel_event(
        WheelEvent::new(0.0, 0.0)
            .at(640.0, 410.0)
            .phase(GesturePhase::Began)
            .precise(true),
    );
    rt.wheel_event(
        WheelEvent::new(-28.0, 0.0)
            .at(640.0, 410.0)
            .phase(GesturePhase::Moved)
            .precise(true),
    );
    rt.wheel_event(
        WheelEvent::new(0.0, 0.0)
            .at(640.0, 410.0)
            .phase(GesturePhase::Ended)
            .precise(true),
    );
    rt.wheel_event(
        WheelEvent::new(-22.0, 0.0)
            .at(640.0, 410.0)
            .phase(GesturePhase::Began)
            .momentum(true)
            .precise(true),
    );
    rt.wheel_event(
        WheelEvent::new(-35.0, 0.0)
            .at(640.0, 410.0)
            .phase(GesturePhase::Moved)
            .momentum(true)
            .precise(true),
    );
    rt.wheel_event(
        WheelEvent::new(0.0, 0.0)
            .at(640.0, 410.0)
            .phase(GesturePhase::Ended)
            .momentum(true)
            .precise(true),
    );
    pump_frames(&mut rt, 15, 0.02);
    assert_eq!(
        rt.state.reading.as_ref().unwrap().current_page_index,
        2,
        "light flick rescued by momentum must advance exactly 1 page"
    );

    // 5. All page & chapter/manga navigation controls live in one aligned row, and returning restores page 2
    rt.update(|s, tx| {
        if let Some(r) = &mut s.reading {
            r.chrome.toggle_side(tx);
        }
    });
    pump_frames(&mut rt, 20, 1.0 / 60.0);

    let prev_btn = rt
        .elements()
        .into_iter()
        .find(|e| e.key.as_deref() == Some("sidebar-prev-ch"))
        .expect("sidebar-prev-ch present");
    let left_btn = rt
        .elements()
        .into_iter()
        .find(|e| e.key.as_deref() == Some("sidebar-left-nav"))
        .expect("sidebar-left-nav present");
    let goto_btn = rt
        .elements()
        .into_iter()
        .find(|e| e.key.as_deref() == Some("sidebar-goto-page"))
        .expect("sidebar-goto-page present");
    let right_btn = rt
        .elements()
        .into_iter()
        .find(|e| e.key.as_deref() == Some("sidebar-right-nav"))
        .expect("sidebar-right-nav present");
    let next_btn = rt
        .elements()
        .into_iter()
        .find(|e| e.key.as_deref() == Some("sidebar-next-ch"))
        .expect("sidebar-next-ch present");
    for other in [&left_btn, &goto_btn, &right_btn, &next_btn] {
        assert!(
            (prev_btn.rect[1] - other.rect[1]).abs() < 8.0,
            "page and chapter/manga controls should share one row: prev={:?}, other={:?}",
            prev_btn.rect,
            other.rect
        );
    }
    assert!(
        !prev_btn.focusable && prev_btn.opacity < 0.5,
        "first manga in collection should disable prev button: focusable={}, opacity={}",
        prev_btn.focusable,
        prev_btn.opacity
    );
    assert!(
        next_btn.focusable && next_btn.opacity > 0.9,
        "single-chapter manga with next manga in collection must enable next button: focusable={}, opacity={}",
        next_btn.focusable,
        next_btn.opacity
    );

    click_element(&mut rt, "sidebar-next-ch");
    for _ in 0..60 {
        std::thread::sleep(std::time::Duration::from_millis(10));
        rt.frame(1.0 / 60.0);
        if rt
            .state
            .reading
            .as_ref()
            .is_some_and(|r| !r.is_loading_chapter && r.manga.title == "Beta")
        {
            break;
        }
    }
    pump_frames(&mut rt, 20, 1.0 / 60.0);
    assert_eq!(rt.state.reading.as_ref().unwrap().manga.title, "Beta");
    assert_eq!(rt.state.selected_manga_id.as_deref(), Some("Beta"));

    let prev_btn_beta = rt
        .elements()
        .into_iter()
        .find(|e| e.key.as_deref() == Some("sidebar-prev-ch"))
        .expect("sidebar-prev-ch on Beta");
    let next_btn_beta = rt
        .elements()
        .into_iter()
        .find(|e| e.key.as_deref() == Some("sidebar-next-ch"))
        .expect("sidebar-next-ch on Beta");
    assert!(
        prev_btn_beta.focusable && prev_btn_beta.opacity > 0.9,
        "second manga in collection must enable prev button in sidebar: focusable={}, opacity={}",
        prev_btn_beta.focusable,
        prev_btn_beta.opacity
    );
    assert!(
        !next_btn_beta.focusable && next_btn_beta.opacity < 0.5,
        "last manga in collection should disable next button: focusable={}, opacity={}",
        next_btn_beta.focusable,
        next_btn_beta.opacity
    );

    click_element(&mut rt, "sidebar-prev-ch");
    for _ in 0..60 {
        std::thread::sleep(std::time::Duration::from_millis(10));
        rt.frame(1.0 / 60.0);
        if rt
            .state
            .reading
            .as_ref()
            .is_some_and(|r| !r.is_loading_chapter && r.manga.title == "Alpha")
        {
            break;
        }
    }
    assert_eq!(rt.state.reading.as_ref().unwrap().manga.title, "Alpha");
    assert_eq!(
        rt.state.reading.as_ref().unwrap().current_page_index,
        2,
        "returning to Alpha via sidebar must restore the page the user was on (page 2), not the last page"
    );

    // 6. End-of-chapter pill appears on last page of single-chapter Alpha and opens Beta
    rt.update(|s, tx| s.reading.as_mut().unwrap().go_to_page(5, tx));
    pump_frames(&mut rt, 4, 1.0 / 60.0);
    assert!(
        rt.find("end-of-chapter-pill").is_some(),
        "end-of-chapter pill should appear when another manga follows in the collection"
    );
}

#[test]
fn reader_manga_switching_respects_library_sort_and_pagination() {
    let dir = TempDir::new("komafold-e2e-sort-pagination");
    let page_png = png_bytes(400, 600);
    // Raw alphabetical order is Alpha (2p), Beta (6p), Gamma (4p).
    // Sorted by PageCount Descending: Beta (6p) -> Gamma (4p) -> Alpha (2p).
    for (manga_name, count) in [("Alpha", 2), ("Beta", 6), ("Gamma", 4)] {
        let manga_dir = dir.path().join(manga_name);
        fs::create_dir_all(&manga_dir).unwrap();
        for i in 1..=count {
            fs::write(manga_dir.join(format!("{i:02}.png")), &page_png).unwrap();
        }
    }

    let mut rt = new_app_runtime((1280.0, 820.0));
    rt.state.page_size = 1;
    rt.state.add_collections(&[dir.path().to_path_buf()]);
    for _ in 0..60 {
        std::thread::sleep(std::time::Duration::from_millis(10));
        rt.frame(1.0 / 60.0);
        if !rt.state.is_scanning() {
            break;
        }
    }

    rt.state.select_sort(LibrarySort::PageCount);
    let ordered_ids: Vec<String> = rt
        .state
        .filtered_mangas()
        .into_iter()
        .map(|m| m.id)
        .collect();
    assert_eq!(ordered_ids, vec!["Beta", "Gamma", "Alpha"]);

    let beta = rt
        .state
        .filtered_mangas()
        .into_iter()
        .find(|m| m.id == "Beta")
        .unwrap();
    rt.state.open_reader(beta, None, Some(0), false);
    rt.frame(1.0 / 60.0);
    assert_eq!(rt.state.library_page, 0);
    assert_eq!(rt.state.selected_manga_id.as_deref(), Some("Beta"));
    assert!(
        rt.state
            .previous_reading_target("Beta", &rt.state.reading.as_ref().unwrap().chapter.id)
            .is_none(),
        "Beta is first under PageCount Descending"
    );
    assert_eq!(
        rt.state
            .next_reading_target("Beta", &rt.state.reading.as_ref().unwrap().chapter.id)
            .map(|(m, _)| m.id)
            .as_deref(),
        Some("Gamma")
    );

    // Next manga -> Gamma (page 1)
    rt.update(|s, tx| s.reader_next_chapter(tx));
    rt.frame(1.0 / 60.0);
    assert_eq!(rt.state.reading.as_ref().unwrap().manga.id, "Gamma");
    assert_eq!(rt.state.selected_manga_id.as_deref(), Some("Gamma"));
    assert_eq!(rt.state.library_page, 1);

    // Next manga -> Alpha (page 2)
    rt.update(|s, tx| s.reader_next_chapter(tx));
    rt.frame(1.0 / 60.0);
    assert_eq!(rt.state.reading.as_ref().unwrap().manga.id, "Alpha");
    assert_eq!(rt.state.selected_manga_id.as_deref(), Some("Alpha"));
    assert_eq!(rt.state.library_page, 2);
    assert!(
        rt.state
            .next_reading_target("Alpha", &rt.state.reading.as_ref().unwrap().chapter.id)
            .is_none(),
        "Alpha is last under PageCount Descending"
    );

    // Previous manga -> Gamma (page 1)
    rt.update(|s, tx| s.reader_previous_chapter(tx));
    rt.frame(1.0 / 60.0);
    assert_eq!(rt.state.reading.as_ref().unwrap().manga.id, "Gamma");
    assert_eq!(rt.state.selected_manga_id.as_deref(), Some("Gamma"));
    assert_eq!(rt.state.library_page, 1);

    // Filter fallback: when current manga is filtered out, navigation still follows sorted_mangas()
    rt.state.filter = LibraryFilter::Completed;
    let ch_id = rt.state.reading.as_ref().unwrap().chapter.id.clone();
    assert_eq!(
        rt.state
            .next_reading_target("Gamma", &ch_id)
            .map(|(m, _)| m.id)
            .as_deref(),
        Some("Alpha")
    );
    assert_eq!(
        rt.state
            .previous_reading_target("Gamma", &ch_id)
            .map(|(m, _)| m.id)
            .as_deref(),
        Some("Beta")
    );
}
