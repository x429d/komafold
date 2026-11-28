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
use crate::{root_view, scene_chapters, scene_help, scene_library, scene_reader, scene_welcome};
use notify::EventKind;
use notify::event::{CreateKind, ModifyKind, RemoveKind, RenameMode};
use rune::{Env, Key, KeyEvent, Mods, PhysicalKeyCode, Runtime};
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
    let dir = TempDir::new("mangla-scan");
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
    let dir = TempDir::new("mangla-deep");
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
    let dir = TempDir::new("mangla-root-manga");
    for i in 1..=3 {
        fs::write(dir.path().join(format!("{i}.png")), b"x").unwrap();
    }
    let snap = LibraryScanner::scan(dir.path()).unwrap();
    assert_eq!(snap.mangas.len(), 1);
    assert_eq!(snap.mangas[0].page_count(), 3);

    let arc_dir = TempDir::new("mangla-arc-col");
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
    let missing = PathBuf::from(format!("/tmp/mangla-nonexistent-{}", Uuid::new_v4()));
    let err = LibraryScanner::scan(&missing).unwrap_err();
    assert!(matches!(err, LibraryScanError::Unreadable(_)));

    let dir = TempDir::new("mangla-file-root");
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
    let dir = TempDir::new("mangla-zip");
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
    let dir = TempDir::new("mangla-media");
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
    let dir = TempDir::new("mangla-persist");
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
    assert!(!ReaderKeyCommand::PageLeft.allows_key_repeat());
    assert!(ReaderKeyCommand::ZoomIn.allows_key_repeat());

    let dir = TempDir::new("mangla-prefetch");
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
