use crate::core::localization::{CountedNoun, LocKey, Localization, t};
use crate::models::{LibraryFilter, MangaCollection};
use crate::state::AppState;
use crate::ui::theme::{Theme, icons, sidebar_toggle_button, window_traffic_lights, wordmark};
use rune::{
    Color, Cursor, Cx, El, Icon, PointerPress, ScrollSpec, Spring, SpringPair, Transition, Tx, col,
    el, icon, row, spacer, text, text_input,
};
use rune_kit::{Kit, Menu, MenuItem};

pub fn sidebar_view(s: &AppState, cx: &Cx<AppState>, kit: &Kit, overlays: &mut Vec<El>) -> El {
    let is_full_screen = cx.is_full_screen();
    let insets = cx.chrome_insets();
    let header = sidebar_header(is_full_screen, insets.leading);
    let search = search_box(s);
    let filters = filter_section(s);
    let collections = collections_section(s, kit, overlays);
    let footer = sidebar_footer(s);

    col()
        .key("library-sidebar")
        .w(244.0)
        .h_full()
        .fill(Theme::BACKGROUND_DEEP)
        .border_sides([0.0, 1.0, 0.0, 0.0], Theme::STROKE)
        .child(header)
        .child(
            col()
                .px(12.0)
                .pb(12.0)
                .gap(16.0)
                .grow(1.0)
                .min_h(0.0)
                .child(search)
                .child(filters)
                .child(collections),
        )
        .child(footer)
}

fn sidebar_header(is_full_screen: bool, leading_inset: f32) -> El {
    let mut header = row()
        .key("sidebar-header")
        .w_full()
        .h(52.0)
        .items_center()
        .pr(12.0)
        .window_drag();
    if cfg!(target_os = "macos") {
        if !is_full_screen {
            header = header.child(el().pl(30.0).child(window_traffic_lights(false)));
        } else {
            header = header.child(el().w(16.0));
        }
        header = header.child(el().pl(12.0).child(wordmark()));
    } else if leading_inset > 0.0 {
        header = header.child(el().pl(leading_inset + 8.0).child(wordmark()));
    } else {
        header = header.child(el().pl(16.0).child(wordmark()));
    }
    header.child(spacer()).child(sidebar_toggle_button(false))
}

fn search_box(s: &AppState) -> El {
    let has_query = !s.search_edit.text.trim().is_empty();
    let input = text_input(&s.search_edit, Theme::ui_font(12.5, 400.0))
        .single_line()
        .key("sidebar-search-input")
        .label(t(LocKey::SearchPlaceholder))
        .grow(1.0)
        .shrink()
        .min_w(0.0)
        .color(Theme::TEXT_PRIMARY)
        .placeholder(t(LocKey::SearchPlaceholder), Theme::TEXT_TERTIARY)
        .caret(Theme::ACCENT, Theme::ACCENT.alpha(0.28))
        .on_edit(|s: &mut AppState| &mut s.search_edit)
        .on_input_change(|s: &mut AppState, _tx| s.clamp_page())
        .on_focus_change(|s: &mut AppState, focused, _tx| {
            s.is_library_search_focused = focused;
        });

    let trailing = if has_query {
        el().key("search-clear")
            .role("button")
            .label(t(LocKey::ResetFilters))
            .cursor(Cursor::Pointer)
            .size(18.0, 18.0)
            .radius(9.0)
            .center()
            .hover(Theme::rgba(1.0, 1.0, 1.0, 0.10))
            .on_press_tx(|s: &mut AppState, _tx| {
                s.search_edit.text.clear();
                s.search_edit.anchor = 0;
                s.search_edit.focus = 0;
                s.clamp_page();
            })
            .child(icon(&icons::CLOSE, 8.5).color(Theme::TEXT_SECONDARY))
    } else {
        el().px(5.0)
            .py(1.5)
            .radius(4.0)
            .fill(Theme::rgba(1.0, 1.0, 1.0, 0.05))
            .child(
                text(if cfg!(target_os = "macos") {
                    "⌘F"
                } else {
                    "Ctrl+F"
                })
                .font(Theme::mono_font(9.5, 500.0))
                .color(Theme::TEXT_TERTIARY),
            )
    };

    row()
        .key("sidebar-search")
        .w_full()
        .h(32.0)
        .px(9.0)
        .gap(7.0)
        .radius(8.0)
        .items_center()
        .fill(Theme::PANEL)
        .border(
            1.0,
            if s.is_library_search_focused {
                Theme::ACCENT.alpha(0.55)
            } else {
                Theme::STROKE
            },
        )
        .child(icon(&icons::SEARCH, 12.0).color(Theme::TEXT_TERTIARY))
        .child(input)
        .child(trailing)
}

fn filter_section(s: &AppState) -> El {
    col()
        .key("sidebar-filters")
        .w_full()
        .gap(2.0)
        .child(filter_row(
            s,
            LibraryFilter::All,
            &icons::BOOKS_STACK,
            t(LocKey::FilterAll),
        ))
        .child(filter_row(
            s,
            LibraryFilter::Reading,
            &icons::BOOK_FILL,
            t(LocKey::FilterReading),
        ))
        .child(filter_row(
            s,
            LibraryFilter::Completed,
            &icons::CHECK_CIRCLE_FILL,
            t(LocKey::FilterCompleted),
        ))
}

fn filter_row(s: &AppState, filter: LibraryFilter, ic: &'static Icon, label: &str) -> El {
    let active = s.filter == filter;
    let count = s.filter_count(filter);
    let mut r = row()
        .key(match filter {
            LibraryFilter::All => "filter-all",
            LibraryFilter::Reading => "filter-reading",
            LibraryFilter::Completed => "filter-completed",
        })
        .role("button")
        .label(label)
        .focusable(true)
        .cursor(Cursor::Pointer)
        .w_full()
        .h(30.0)
        .px(9.0)
        .radius(7.0)
        .items_center()
        .gap(8.0)
        .motion(Theme::SNAPPY)
        .hover(if active {
            Color::TRANSPARENT
        } else {
            Theme::rgba(1.0, 1.0, 1.0, 0.04)
        })
        .on_press(move |s: &mut AppState| s.set_filter(filter));

    if active {
        r = r.child(
            el().key("library-filter-pill")
                .matched("library-filter-pill")
                .matched_in_place()
                .matched_motion(Theme::SNAPPY)
                .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                .radius(7.0)
                .fill(Theme::PANEL_STRONG)
                .border(1.0, Theme::STROKE),
        );
    }

    r.child(icon(ic, 13.0).color(if active {
        Theme::ACCENT
    } else {
        Theme::TEXT_TERTIARY
    }))
    .child(
        text(label)
            .font(Theme::ui_font(12.5, if active { 600.0 } else { 500.0 }))
            .color(if active {
                Theme::TEXT_PRIMARY
            } else {
                Theme::TEXT_SECONDARY
            })
            .grow(1.0),
    )
    .child(
        text(count.to_string())
            .font(Theme::mono_font(11.0, 500.0))
            .color(if active {
                Theme::TEXT_SECONDARY
            } else {
                Theme::TEXT_TERTIARY
            }),
    )
}

fn collections_section(s: &AppState, kit: &Kit, overlays: &mut Vec<El>) -> El {
    let header = row()
        .w_full()
        .px(6.0)
        .items_center()
        .child(
            text(t(LocKey::CollectionsHeader))
                .font(Theme::rounded_font(10.0, 700.0).tracking(1.3))
                .color(Theme::TEXT_TERTIARY),
        )
        .child(spacer())
        .child(
            el().key("sidebar-add-collection")
                .role("button")
                .label(t(LocKey::AddCollectionHelp))
                .help(t(LocKey::AddCollectionHelp))
                .focusable(true)
                .cursor(Cursor::Pointer)
                .size(22.0, 22.0)
                .radius(6.0)
                .center()
                .hover(Theme::rgba(1.0, 1.0, 1.0, 0.06))
                .on_press_tx(|s: &mut AppState, tx| s.prompt_add_collection(tx))
                .child(icon(&icons::PLUS, 11.0).color(Theme::TEXT_SECONDARY)),
        );

    let mut list = col()
        .key("collections-scroll")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .scroll(ScrollSpec::default())
        .gap(2.0);

    for collection in &s.collections {
        list = list.child(collection_row(s, collection, kit, overlays));
    }

    col()
        .key("sidebar-collections")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .gap(6.0)
        .on_drop_files(|s: &mut AppState, paths, _tx| {
            s.add_collections(paths);
        })
        .child(header)
        .child(list)
}

fn collection_row(
    s: &AppState,
    collection: &MangaCollection,
    kit: &Kit,
    overlays: &mut Vec<El>,
) -> El {
    let id = collection.id;
    let selected = s.selected_collection_id == Some(id);
    let scanning = s.scanning_collection_ids.contains(&id);
    let unavailable = !collection.is_available;
    let count_text = if scanning {
        "…".to_string()
    } else {
        collection.mangas.len().to_string()
    };

    let mut trigger = row()
        .key(format!("col-{id}"))
        .role("button")
        .label(collection.name.clone())
        .focusable(true)
        .cursor(Cursor::Pointer)
        .w_full()
        .h(32.0)
        .px(9.0)
        .radius(7.0)
        .items_center()
        .gap(8.0)
        .motion(Theme::SNAPPY)
        .fill(if selected {
            Theme::ACCENT.alpha(0.13)
        } else {
            Color::TRANSPARENT
        })
        .hover(if selected {
            Color::TRANSPARENT
        } else {
            Theme::rgba(1.0, 1.0, 1.0, 0.04)
        })
        .border(
            1.0,
            if selected {
                Theme::ACCENT.alpha(0.22)
            } else {
                Color::TRANSPARENT
            },
        )
        .on_press(move |s: &mut AppState| s.select_collection(id))
        .on_secondary_press(move |s: &mut AppState, press: PointerPress, _tx: &mut Tx| {
            s.close_menus();
            s.collection_context_menu = Some((id, [press.x, press.y]));
        });

    if selected {
        trigger = trigger.child(
            el().key(format!("col-indicator-{id}"))
                .pin(Some(0.0), Some(7.0), None, Some(7.0))
                .w(3.0)
                .radius(1.5)
                .fill(Theme::ACCENT)
                .transition(
                    Transition::scale(0.8)
                        .combined(Transition::opacity())
                        .springs(SpringPair::new(Theme::SNAPPY, Spring::smooth(0.14, 0.0))),
                ),
        );
    }

    let trigger = trigger
        .child(
            icon(
                if unavailable {
                    &icons::TRIANGLE_WARN
                } else {
                    &icons::FOLDER
                },
                13.0,
            )
            .color(if unavailable {
                Theme::ACCENT_SOFT
            } else if selected {
                Theme::ACCENT
            } else {
                Theme::TEXT_TERTIARY
            }),
        )
        .child(
            text(collection.name.clone())
                .font(Theme::ui_font(12.5, if selected { 600.0 } else { 500.0 }))
                .color(if selected {
                    Theme::TEXT_PRIMARY
                } else {
                    Theme::TEXT_SECONDARY
                })
                .truncate()
                .grow(1.0)
                .shrink()
                .min_w(0.0)
                .help_when_truncated(collection.name.clone()),
        )
        .child(
            text(count_text)
                .font(Theme::mono_font(10.5, 500.0))
                .color(Theme::TEXT_TERTIARY),
        );

    let open_point = s
        .collection_context_menu
        .filter(|(cid, _)| *cid == id)
        .map(|(_, pt)| PointerPress { x: pt[0], y: pt[1] });

    let path = collection.directory_path.clone();
    let mut menu = Menu::new(format!("col-ctx-{id}"))
        .standard()
        .open(open_point.is_some())
        .on_close(|s: &mut AppState| s.collection_context_menu = None)
        .item(
            MenuItem::new(t(LocKey::RevealInFinder))
                .icon(&icons::FOLDER)
                .on_select_tx(move |s: &mut AppState, tx| {
                    s.collection_context_menu = None;
                    s.reveal_path(&path, tx);
                }),
        )
        .separator()
        .item(
            MenuItem::new(t(LocKey::RemoveFromApp))
                .icon(&icons::TRASH)
                .danger(true)
                .on_select(move |s: &mut AppState| {
                    s.collection_context_menu = None;
                    s.remove_collection(id);
                }),
        )
        .trigger(trigger);
    if let Some(p) = open_point {
        menu = menu.at(p.x, p.y);
    }
    menu.build(kit, overlays)
}

fn sidebar_footer(s: &AppState) -> El {
    let total = s.mangas().len();
    let loc = Localization::current();
    let summary = if s.is_scanning_selected() {
        t(LocKey::ScanningCollection).to_string()
    } else {
        loc.counted(total, CountedNoun::Manga, false)
    };

    row()
        .key("sidebar-footer")
        .w_full()
        .h(40.0)
        .px(12.0)
        .items_center()
        .border_sides([1.0, 0.0, 0.0, 0.0], Theme::STROKE)
        .child(
            text(summary)
                .font(Theme::ui_font(11.0, 500.0))
                .color(Theme::TEXT_TERTIARY)
                .truncate()
                .grow(1.0)
                .shrink()
                .min_w(0.0),
        )
        .child(
            el().key("sidebar-refresh")
                .role("button")
                .label(t(LocKey::RefreshCollection))
                .help(t(LocKey::RefreshCollectionHelp))
                .focusable(true)
                .cursor(Cursor::Pointer)
                .size(26.0, 26.0)
                .radius(6.0)
                .center()
                .hover(Theme::rgba(1.0, 1.0, 1.0, 0.06))
                .on_press(|s: &mut AppState| s.refresh())
                .child(icon(&icons::REFRESH, 12.0).color(Theme::TEXT_SECONDARY)),
        )
}
