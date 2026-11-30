mod core;
mod models;
mod state;
#[cfg(test)]
mod tests;
mod ui;

use crate::core::localization::{LocKey, t};
use crate::core::ordering::LibraryMoveDirection;
use crate::core::reader_logic::{ReaderInteraction, ReaderKeyCommand, ReaderShortcuts};
use crate::models::{
    ChapterItem, MangaCollection, MangaItem, PageItem, PageSource, ReadingDirection,
};
use crate::state::AppState;
use crate::state::reading_session::ReadingSession;
use crate::ui::library::library_view;
use crate::ui::reader::reader_view;
use crate::ui::sidebar::sidebar_view;
use crate::ui::theme::Theme;
use crate::ui::welcome::{about_modal, error_modal, welcome_view};
use rune::{
    App, AppSpec, ColorScheme, Cx, Edge, El, HelpLook, Key, KeyEvent, MenuItem, PhysicalKeyCode,
    Spring, SpringPair, Titlebar, Transition, Tx, el, row,
};
use std::path::PathBuf;
use uuid::Uuid;

fn main() {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("warn")).init();

    let mut spec = AppSpec::new("Mangla", (1280.0, 820.0), AppState::new, root_view);
    spec.min_size = Some((840.0, 560.0));
    spec.setup = Some(|s: &mut AppState, waker| {
        let args = rune::extra_args();
        s.setup(waker, &args);
    });
    spec.poll = Some(|s: &mut AppState, clock, tx| s.poll(clock, tx));
    spec.on_key = Some(handle_key);
    spec.scenes = &[
        ("welcome", scene_welcome),
        ("library", scene_library),
        ("reader", scene_reader),
        ("help", scene_help),
        ("chapters", scene_chapters),
    ];

    #[cfg(target_os = "macos")]
    let titlebar = Titlebar::new(36.0).controls(false);
    #[cfg(not(target_os = "macos"))]
    let titlebar = Titlebar::new(36.0);

    let mut app = App::new(spec)
        .titlebar(titlebar)
        .color_scheme(ColorScheme::Dark)
        .standard_menus()
        .on_open_files(|s: &mut AppState, paths, _tx| s.add_collections(paths))
        .on_close(|s: &mut AppState, _tx| s.shutdown())
        .on_quit(|s: &mut AppState, _tx| s.shutdown());

    app = register_menus(app);
    app.run();
}

fn register_menus(mut app: App<AppState>) -> App<AppState> {
    app = app.menu_item(MenuItem::about(
        t(LocKey::MenuAbout),
        |s: &mut AppState, _tx| {
            s.about_open = true;
        },
    ));

    let mut file_open = MenuItem::new(t(LocKey::MenuAddCollection), |s: &mut AppState, tx| {
        s.prompt_add_collection(tx);
    })
    .menu(t(LocKey::MenuFile));
    if let Ok(sc) = "mod+o".parse() {
        file_open = file_open.key_equivalent(sc);
    }

    let mut file_refresh = MenuItem::new(t(LocKey::RefreshCollection), |s: &mut AppState, _tx| {
        s.refresh()
    })
    .menu(t(LocKey::MenuFile));
    if let Ok(sc) = "mod+shift+r".parse() {
        file_refresh = file_refresh.key_equivalent(sc);
    }

    let mut file_close_reader =
        MenuItem::new(t(LocKey::MenuCloseReader), |s: &mut AppState, _tx| {
            s.close_reader()
        })
        .menu(t(LocKey::MenuFile));
    if let Ok(sc) = "mod+shift+w".parse() {
        file_close_reader = file_close_reader.key_equivalent(sc);
    }

    let mut view_sidebar = MenuItem::new(t(LocKey::MenuToggleSidebar), |s: &mut AppState, tx| {
        if let Some(r) = &mut s.reading {
            r.chrome.toggle_side(tx);
        } else {
            s.toggle_sidebar();
        }
    })
    .menu(t(LocKey::MenuView));
    if let Ok(sc) = "mod+backslash".parse() {
        view_sidebar = view_sidebar.key_equivalent(sc);
    }

    let mut edit_find = MenuItem::new(t(LocKey::MenuFind), |s: &mut AppState, tx| {
        if s.reading.is_none() && !s.collections.is_empty() {
            s.focus_library_search(tx);
        }
    })
    .menu(t(LocKey::MenuEdit));
    if let Ok(sc) = "mod+f".parse() {
        edit_find = edit_find.key_equivalent(sc);
    }

    let mut help_controls =
        MenuItem::new(t(LocKey::MenuReaderControls), |s: &mut AppState, _tx| {
            if let Some(r) = &mut s.reading {
                r.toggle_help();
            }
        })
        .menu(t(LocKey::MenuHelp));
    if let Ok(sc) = "mod+slash".parse() {
        help_controls = help_controls.key_equivalent(sc);
    }

    app.menu_item(file_open)
        .menu_item(file_refresh)
        .menu_item(file_close_reader)
        .menu_item(view_sidebar)
        .menu_item(edit_find)
        .menu_item(help_controls)
}

fn root_view(s: &AppState, cx: &mut Cx<AppState>) -> El {
    cx.foreground(Theme::TEXT_PRIMARY);
    cx.focus_ring(2.0, 2.0, Theme::ACCENT.alpha(0.65));
    cx.help_look(
        HelpLook::system(true)
            .fill(Theme::PANEL_STRONG)
            .ink(Theme::TEXT_PRIMARY)
            .ring(1.0, Theme::STROKE_STRONG)
            .radius(6.0)
            .padding(8.0, 4.0)
            .font(Theme::ui_font(11.5, 500.0))
            .max_width(Some(360.0))
            .delay(0.22)
            .skip_delay(0.3)
            .fade(0.08, 0.06, 0.97),
    );

    let kit = Theme::kit();
    let mut overlays = Vec::new();

    let is_reading = s.reading.is_some();
    let mut body = el().key("mangla-body-stack").w_full().h_full();

    if s.collections.is_empty() {
        body = body.child(welcome_view(s, cx, &mut overlays).transition(
            Transition::opacity().springs(SpringPair::new(
                Spring::smooth(0.25, 0.0),
                Spring::smooth(0.20, 0.0),
            )),
        ));
    } else {
        let mut shell = row().key("library-shell").w_full().h_full();
        if !s.sidebar_collapsed {
            shell = shell.child(
                sidebar_view(s, cx, &kit, &mut overlays).transition(
                    Transition::move_edge(Edge::Leading)
                        .combined(Transition::opacity())
                        .springs(SpringPair::new(
                            Spring::smooth(0.25, 0.0),
                            Spring::smooth(0.20, 0.0),
                        )),
                ),
            );
        }
        shell = shell.child(
            library_view(s, cx, &kit, &mut overlays)
                .hold_landing_width()
                .animate_layout(),
        );
        if is_reading {
            shell = shell
                .opacity(0.0)
                .opacity_motion(Spring::smooth(0.24, 0.0))
                .inert();
        } else {
            shell = shell.opacity(1.0).opacity_motion(Spring::smooth(0.24, 0.0));
        }
        body = body.child(
            shell.transition(Transition::opacity().springs(SpringPair::new(
                Spring::smooth(0.25, 0.0),
                Spring::smooth(0.20, 0.0),
            ))),
        );
    }

    if let Some(session) = &s.reading {
        let reader_tr = Transition::asymmetric(
            Transition::scale(1.012).combined(Transition::opacity()),
            Transition::opacity(),
        )
        .springs(SpringPair::new(
            Spring::smooth(0.28, 0.0),
            Spring::smooth(0.22, 0.0),
        ));
        body = body.child(
            el().key("reader-shell")
                .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                .transition(reader_tr)
                .child(reader_view(s, session, cx, &kit, &mut overlays)),
        );
    }

    if let Some(about) = about_modal(s) {
        overlays.push(about);
    }
    if let Some(err) = error_modal(s) {
        overlays.push(err);
    }

    let wrapped = el()
        .key("mangla-root-viewport")
        .w_full()
        .h_full()
        .on_layout_tx(|s: &mut AppState, rect: [f32; 4], tx| {
            let next = [rect[2], rect[3]];
            let win_changed = (next[0] - s.window_size[0]).abs() > 0.5
                || (next[1] - s.window_size[1]).abs() > 0.5;
            let reader_changed = s.reading.as_ref().is_some_and(|r| {
                (next[0] - r.viewport_size[0]).abs() > 0.5
                    || (next[1] - r.viewport_size[1]).abs() > 0.5
            });
            if win_changed || reader_changed {
                s.window_size = next;
                if let Some(r) = &mut s.reading {
                    r.viewport_size = next;
                }
            } else {
                tx.live_only();
            }
        })
        .child(body);

    rune_kit::root(wrapped, overlays)
}

fn handle_key(s: &mut AppState, ev: &KeyEvent, tx: &mut Tx) -> bool {
    if s.about_open {
        if matches!(ev.key, Key::Escape) {
            s.about_open = false;
            return true;
        }
        return false;
    }
    if s.error_message.is_some() {
        if matches!(ev.key, Key::Escape) {
            s.error_message = None;
            return true;
        }
        return false;
    }

    if ev.is_command('o')
        && (!cfg!(target_os = "macos") || !ev.mods.ctrl)
        && !ev.mods.shift
        && !ev.mods.alt
    {
        s.prompt_add_collection(tx);
        return true;
    }

    if ev.is_command('r')
        && (!cfg!(target_os = "macos") || !ev.mods.ctrl)
        && !ev.mods.alt
        && s.reading.is_none()
        && !s.collections.is_empty()
    {
        s.refresh();
        return true;
    }

    if ev.is_command('\\')
        && (!cfg!(target_os = "macos") || !ev.mods.ctrl)
        && !ev.mods.shift
        && !ev.mods.alt
    {
        if let Some(r) = &mut s.reading {
            r.chrome.toggle_side(tx);
        } else if !s.collections.is_empty() {
            s.toggle_sidebar();
        }
        return true;
    }

    if ev.is_command('f')
        && (!cfg!(target_os = "macos") || !ev.mods.ctrl)
        && !ev.mods.shift
        && !ev.mods.alt
        && s.reading.is_none()
    {
        if !s.collections.is_empty() {
            s.focus_library_search(tx);
            return true;
        }
    }

    if let Some(r) = &mut s.reading {
        if s.reader_context_menu.is_some() {
            if matches!(ev.key, Key::Escape) {
                s.reader_context_menu = None;
                return true;
            }
            return false;
        }
        if r.is_page_entry_visible {
            if matches!(ev.key, Key::Escape) {
                r.cancel_page_entry();
                return true;
            }
            return false;
        }
        if r.is_chapter_picker_visible {
            if matches!(ev.key, Key::Escape) {
                r.hide_chapter_picker();
                return true;
            }
            return false;
        }
        if r.is_help_visible {
            if matches!(ev.key, Key::Escape)
                || ReaderShortcuts::is_help_key(ev, tx.physical_key(), tx.key_base())
            {
                r.hide_help();
                return true;
            }
            return false;
        }

        let Some(cmd) =
            ReaderShortcuts::command(ev, tx.physical_key(), tx.key_base(), r.layout_mode)
        else {
            return false;
        };

        match cmd {
            ReaderKeyCommand::PageLeft => {
                let forward = ReaderInteraction::is_next_for_arrow(r.direction, true);
                s.reader_step(forward, tx);
            }
            ReaderKeyCommand::PageRight => {
                let forward = ReaderInteraction::is_next_for_arrow(r.direction, false);
                s.reader_step(forward, tx);
            }
            ReaderKeyCommand::PageForward => s.reader_step(true, tx),
            ReaderKeyCommand::PageBackward => s.reader_step(false, tx),
            ReaderKeyCommand::ChapterForward => s.reader_next_chapter(tx),
            ReaderKeyCommand::ChapterBackward => s.reader_previous_chapter(tx),
            ReaderKeyCommand::ChapterList => r.toggle_chapter_picker(tx),
            ReaderKeyCommand::FirstPage => r.go_to_page(0, tx),
            ReaderKeyCommand::LastPage => {
                let last = r.total_pages().saturating_sub(1);
                r.go_to_page(last, tx);
            }
            ReaderKeyCommand::ScreenForward => s.reader_screen_step(true, tx),
            ReaderKeyCommand::ScreenBackward => s.reader_screen_step(false, tx),
            ReaderKeyCommand::Layout(mode) => r.set_layout_mode(mode, &mut s.prefs, tx),
            ReaderKeyCommand::ToggleDirection => r.toggle_direction(&mut s.prefs),
            ReaderKeyCommand::ToggleCoverPageOffset => r.toggle_cover_page_offset(&mut s.prefs),
            ReaderKeyCommand::Fit(fit) => r.set_fit_mode(fit, &mut s.prefs, tx),
            ReaderKeyCommand::ZoomIn => r.zoom_in(tx),
            ReaderKeyCommand::ZoomOut => r.zoom_out(tx),
            ReaderKeyCommand::ResetZoom => r.reset_zoom(true, tx),
            ReaderKeyCommand::ToggleFullScreen => tx.toggle_full_screen(),
            ReaderKeyCommand::ToggleHelp => r.toggle_help(),
            ReaderKeyCommand::PageEntry => r.begin_page_entry(tx),
            ReaderKeyCommand::Close => s.close_reader(),
        }
        return true;
    }

    // Modal Escape dismissal on library / welcome
    if matches!(ev.key, Key::Escape) {
        if s.sort_menu_open
            || s.actions_menu_open
            || s.collection_context_menu.is_some()
            || s.card_context_menu.is_some()
        {
            s.close_menus();
            return true;
        }
    }

    // Library grid navigation
    if !s.collections.is_empty() && !s.is_library_search_focused {
        match ev.key {
            Key::Left => {
                s.move_library_selection(LibraryMoveDirection::Left);
                return true;
            }
            Key::Right => {
                s.move_library_selection(LibraryMoveDirection::Right);
                return true;
            }
            Key::Up => {
                s.move_library_selection(LibraryMoveDirection::Up);
                return true;
            }
            Key::Down => {
                s.move_library_selection(LibraryMoveDirection::Down);
                return true;
            }
            Key::Enter if !ev.mods.cmd && !ev.mods.ctrl => {
                s.open_selected_manga();
                return true;
            }
            _ => {}
        }
        if matches!(tx.physical_key(), Some(PhysicalKeyCode::KeyG)) && ev.mods.shift {
            return false;
        }
    }

    let _ = ReadingDirection::Rtl;
    false
}

// MARK: - Headless Visual Verification Scenes

fn scene_welcome(s: &mut AppState) {
    s.is_demo_scene = true;
    s.persistence_enabled = false;
    s.prefs = crate::core::persistence::AppPreferences::default();
    s.prefs.persistence_enabled = false;
    s.collections.clear();
    s.selected_collection_id = None;
    s.reading = None;
    s.show_structure = true;
}

fn demo_collection() -> (Uuid, MangaCollection) {
    let col_id = Uuid::from_u128(0x1111_2222_3333_4444_5555_6666_7777_8888);
    let titles = [
        ("Akira", 6, 38),
        ("Blame!", 10, 32),
        ("Mushishi", 5, 42),
        ("Dorohedoro", 8, 28),
        ("Vagabond", 12, 34),
        ("Monster", 9, 26),
        ("Ping Pong", 5, 30),
        ("Yokohama Kaidashi Kikou", 7, 24),
    ];

    let mangas: Vec<MangaItem> = titles
        .iter()
        .enumerate()
        .map(|(idx, (title, ch_count, pg_count))| {
            let chapters: Vec<ChapterItem> = (0..*ch_count)
                .map(|c| {
                    let pages = (0..*pg_count)
                        .map(|p| {
                            PageItem::new(PageSource::ImageFile(PathBuf::from(format!(
                                "/tmp/mangla-demo/{title}/ch{c}/{p:03}.png"
                            ))))
                        })
                        .collect();
                    ChapterItem {
                        id: format!("{title}/Vol {:02}", c + 1),
                        title: format!("Vol {:02}", c + 1),
                        container_path: PathBuf::from(format!(
                            "/tmp/mangla-demo/{title}/Vol {:02}",
                            c + 1
                        )),
                        pages,
                    }
                })
                .collect();
            MangaItem {
                id: (*title).to_string(),
                title: (*title).to_string(),
                container_path: PathBuf::from(format!("/tmp/mangla-demo/{title}")),
                chapters,
                added_at: Some(1_700_000_000 + idx as i64 * 100),
                modified_at: Some(1_700_000_000 + idx as i64 * 200),
            }
        })
        .collect();

    let demo_dir = std::env::temp_dir().join("mangla-demo");
    let _ = std::fs::create_dir_all(&demo_dir);
    let collection = MangaCollection {
        id: col_id,
        name: "Studio Shelf".to_string(),
        directory_path: demo_dir,
        mangas,
        is_available: true,
        last_manga_id: Some("Akira".to_string()),
        bookmark: None,
    };
    (col_id, collection)
}

fn scene_library(s: &mut AppState) {
    s.is_demo_scene = true;
    s.persistence_enabled = false;
    s.prefs = crate::core::persistence::AppPreferences::default();
    s.prefs.persistence_enabled = false;
    let (col_id, collection) = demo_collection();
    s.collections = vec![collection];
    s.selected_collection_id = Some(col_id);
    s.scanned_collection_ids.insert(col_id);
    s.selected_manga_id = Some("Blame!".to_string());

    let mut col_progress = std::collections::HashMap::new();
    col_progress.insert(
        "Akira".to_string(),
        crate::models::MangaProgress {
            chapters: [(
                "Akira/Vol 02".to_string(),
                crate::models::ChapterProgress {
                    page_index: 17,
                    is_completed: false,
                    updated_at: chrono::Utc::now(),
                },
            )]
            .into_iter()
            .collect(),
            last_chapter_id: Some("Akira/Vol 02".to_string()),
            updated_at: chrono::Utc::now(),
        },
    );
    col_progress.insert(
        "Ping Pong".to_string(),
        crate::models::MangaProgress {
            chapters: (0..5)
                .map(|c| {
                    (
                        format!("Ping Pong/Vol {:02}", c + 1),
                        crate::models::ChapterProgress {
                            page_index: 29,
                            is_completed: true,
                            updated_at: chrono::Utc::now(),
                        },
                    )
                })
                .collect(),
            last_chapter_id: Some("Ping Pong/Vol 05".to_string()),
            updated_at: chrono::Utc::now(),
        },
    );
    s.progress_by_collection
        .insert(col_id.to_string(), col_progress);
}

fn scene_reader(s: &mut AppState) {
    scene_library(s);
    if let Some(manga) = s.collections[0].mangas.first().cloned() {
        let ch = manga.chapters[1].clone();
        let mut session = ReadingSession::new(manga, ch, 11, &s.prefs, None);
        session.viewport_size = s.window_size;
        let slots = session
            .chapter
            .pages
            .iter()
            .map(|p| crate::models::PageSlot::new(p.source.clone(), [1200.0, 1750.0]))
            .collect();
        session.set_demo_slots(slots, 11);
        session.chrome.is_side_visible = true;
        s.reading = Some(session);
    }
}

fn scene_help(s: &mut AppState) {
    scene_reader(s);
    if let Some(r) = &mut s.reading {
        r.chrome.hide_all();
        r.is_help_visible = true;
    }
}

fn scene_chapters(s: &mut AppState) {
    scene_reader(s);
    if let Some(r) = &mut s.reading {
        r.chrome.hide_all();
        r.is_chapter_picker_visible = true;
    }
}
