use crate::core::localization::{CountedNoun, LocKey, Localization, t, tf1, tf2, tf3};
use crate::core::ordering::ChapterMenu;
use crate::models::{
    ChapterItem, LibraryFilter, LibrarySort, LibrarySortOrder, MangaCollection, MangaItem,
    ReadingStatus,
};
use crate::state::AppState;
use crate::ui::theme::{
    Theme, icons, progress_track, secondary_button, sidebar_toggle_button, status_badge,
    thumbnail_image, title_placeholder, window_traffic_lights,
};
use rune::{
    Align, Color, Cursor, Curve, Cx, Easing, El, PointerPress, ScrollPos, ScrollSpec, Spring,
    SpringPair, SurfaceFit, Transition, Tx, col, el, icon, row, spacer, text,
};
use rune_kit::{Kit, Menu, MenuEntry, MenuItem, scroll_bar};

pub fn library_view(s: &AppState, cx: &Cx<AppState>, kit: &Kit, overlays: &mut Vec<El>) -> El {
    let selected = s.selected_collection();
    let header = library_header(s, cx, selected, kit, overlays);

    let body = if let Some(col_item) = selected
        && !col_item.is_available
    {
        unavailable_collection_view(col_item)
    } else if s.is_loading_selected_collection() {
        loading_collection_view()
    } else {
        library_grid_content(s, kit, overlays)
    };

    col()
        .key("library-main")
        .grow(1.0)
        .min_w(0.0)
        .h_full()
        .fill(Theme::BACKGROUND)
        .on_drop_files(|s: &mut AppState, paths, _tx| {
            s.add_collections(paths);
        })
        .child(header)
        .child(body)
}

fn library_header(
    s: &AppState,
    cx: &Cx<AppState>,
    selected: Option<&MangaCollection>,
    kit: &Kit,
    overlays: &mut Vec<El>,
) -> El {
    let is_full_screen = cx.is_full_screen();
    let insets = cx.chrome_insets();
    let top_pad = if s.sidebar_collapsed && cfg!(target_os = "macos") {
        18.0
    } else if !cfg!(target_os = "macos") && insets.height > 0.0 {
        14.0_f32.max(insets.height * 0.45)
    } else {
        14.0
    };

    let mut lead = row().items_center().gap(10.0);
    if s.sidebar_collapsed {
        if cfg!(target_os = "macos") && !is_full_screen {
            lead = lead.child(el().pl(30.0).child(window_traffic_lights(false)));
        } else if !cfg!(target_os = "macos") && insets.leading > 0.0 {
            lead = lead.child(el().w(insets.leading + 8.0));
        } else {
            lead = lead.child(el().w(18.0));
        }
        lead = lead.child(sidebar_toggle_button(true));
    } else {
        lead = lead.child(el().w(30.0));
    }

    let loc = Localization::current();
    let filtered = s.filtered_mangas();
    let count_text = if selected.is_none() {
        String::new()
    } else if s.is_scanning_selected() {
        t(LocKey::ScanningCollection).to_string()
    } else {
        loc.counted(filtered.len(), CountedNoun::Manga, false)
    };

    let title_block = col()
        .gap(2.0)
        .shrink()
        .min_w(0.0)
        .child(
            text(s.project_name())
                .font(Theme::rounded_font(20.0, 700.0))
                .color(Theme::TEXT_PRIMARY)
                .truncate()
                .help_when_truncated(s.project_name()),
        )
        .child(
            text(count_text)
                .font(Theme::ui_font(12.0, 500.0))
                .color(Theme::TEXT_TERTIARY)
                .truncate(),
        );

    let mut controls = row().items_center().gap(8.0);
    if selected.is_some() {
        controls = controls
            .child(sort_menu_button(s, kit, overlays))
            .child(actions_menu_button(s, selected, kit, overlays));
    }

    row()
        .key("library-header")
        .w_full()
        .pt(top_pad)
        .pb(14.0)
        .pr(30.0 + insets.trailing)
        .items_center()
        .gap(14.0)
        .window_drag()
        .child(lead)
        .child(title_block)
        .child(spacer())
        .child(controls)
}

fn sort_menu_button(s: &AppState, kit: &Kit, overlays: &mut Vec<El>) -> El {
    let sort_label = t(sort_loc_key(s.prefs.sort));
    let dir_icon = match s.prefs.sort_order {
        LibrarySortOrder::Ascending => &icons::ARROW_UP,
        LibrarySortOrder::Descending => &icons::ARROW_DOWN,
    };

    let trigger = row()
        .key("sort-trigger")
        .role("button")
        .label(t(LocKey::SortByHelp))
        .help(t(LocKey::SortByHelp))
        .focusable(true)
        .cursor(Cursor::Pointer)
        .h(30.0)
        .px(11.0)
        .radius(8.0)
        .items_center()
        .gap(7.0)
        .fill(Theme::PANEL)
        .hover(Theme::rgba(1.0, 1.0, 1.0, 0.05))
        .press(Theme::rgba(1.0, 1.0, 1.0, 0.09))
        .border(1.0, Theme::STROKE)
        .on_press(|s: &mut AppState| {
            let next = !s.sort_menu_open;
            s.close_menus();
            s.sort_menu_open = next;
        })
        .child(icon(&icons::SORT_ARROWS, 12.0).color(Theme::TEXT_SECONDARY))
        .child(
            text(sort_label)
                .font(Theme::ui_font(12.0, 500.0))
                .color(Theme::TEXT_PRIMARY),
        )
        .child(icon(dir_icon, 11.0).color(Theme::TEXT_TERTIARY));

    let mut menu = Menu::new("sort-menu")
        .standard()
        .open(s.sort_menu_open)
        .on_close(|s: &mut AppState| s.sort_menu_open = false)
        .trigger(trigger);

    for sort in LibrarySort::ALL {
        let checked = s.prefs.sort == sort;
        menu = menu.item(
            MenuItem::new(t(sort_loc_key(sort)))
                .checked(checked)
                .on_select(move |s: &mut AppState| {
                    s.sort_menu_open = false;
                    s.select_sort(sort);
                }),
        );
    }

    menu = menu
        .separator()
        .item(
            MenuItem::new(t(LocKey::SortAscending))
                .checked(s.prefs.sort_order == LibrarySortOrder::Ascending)
                .on_select(|s: &mut AppState| {
                    s.sort_menu_open = false;
                    s.set_sort_order(LibrarySortOrder::Ascending);
                }),
        )
        .item(
            MenuItem::new(t(LocKey::SortDescending))
                .checked(s.prefs.sort_order == LibrarySortOrder::Descending)
                .on_select(|s: &mut AppState| {
                    s.sort_menu_open = false;
                    s.set_sort_order(LibrarySortOrder::Descending);
                }),
        );

    menu.build(kit, overlays)
}

fn actions_menu_button(
    s: &AppState,
    selected: Option<&MangaCollection>,
    kit: &Kit,
    overlays: &mut Vec<El>,
) -> El {
    let trigger = el()
        .key("actions-trigger")
        .role("button")
        .label(t(LocKey::CollectionActions))
        .help(t(LocKey::CollectionActions))
        .focusable(true)
        .cursor(Cursor::Pointer)
        .size(30.0, 30.0)
        .radius(8.0)
        .center()
        .fill(Theme::PANEL)
        .hover(Theme::rgba(1.0, 1.0, 1.0, 0.05))
        .press(Theme::rgba(1.0, 1.0, 1.0, 0.09))
        .border(1.0, Theme::STROKE)
        .on_press(|s: &mut AppState| {
            let next = !s.actions_menu_open;
            s.close_menus();
            s.actions_menu_open = next;
        })
        .child(icon(&icons::ELLIPSIS, 13.0).color(Theme::TEXT_SECONDARY));

    let path = selected.map(|c| c.directory_path.clone());
    let mut menu = Menu::new("actions-menu")
        .standard()
        .open(s.actions_menu_open)
        .on_close(|s: &mut AppState| s.actions_menu_open = false)
        .item(
            MenuItem::new(t(LocKey::RefreshCollection))
                .icon(&icons::REFRESH)
                .on_select(|s: &mut AppState| {
                    s.actions_menu_open = false;
                    s.refresh();
                }),
        );
    if let Some(p) = path {
        menu = menu.item(
            MenuItem::new(t(LocKey::RevealInFinder))
                .icon(&icons::FOLDER)
                .on_select_tx(move |s: &mut AppState, tx| {
                    s.actions_menu_open = false;
                    s.reveal_path(&p, tx);
                }),
        );
    }
    menu = menu.separator().item(
        MenuItem::new(t(LocKey::RemoveFromApp))
            .icon(&icons::TRASH)
            .danger(true)
            .on_select(|s: &mut AppState| {
                s.actions_menu_open = false;
                s.remove_selected_collection();
            }),
    );

    menu.trigger(trigger).build(kit, overlays)
}

fn library_grid_content(s: &AppState, kit: &Kit, overlays: &mut Vec<El>) -> El {
    let filtered = s.filtered_mangas();
    if filtered.is_empty() {
        return if s.mangas().is_empty() {
            empty_collection_view()
        } else {
            no_search_results_view(s)
        };
    }

    let has_active_filter = s.filter != LibraryFilter::All || !s.search_edit.text.trim().is_empty();
    let page_items = s.page_mangas();

    let mut content = col()
        .key("library-scroll-content")
        .w_full()
        .px(30.0)
        .pt(6.0)
        .pb(36.0)
        .gap(26.0);

    if !has_active_filter && let Some((manga, chapter, page)) = s.continue_target() {
        content = content.child(continue_banner(s, &manga, &chapter, page));
    }

    let mut grid_el = el()
        .key("library-cards-grid")
        .w_full()
        .auto_fill_columns(220.0)
        .gap(24.0)
        .on_layout(|s: &mut AppState, rect: [f32; 4]| {
            let w = rect[2].max(220.0);
            let cols = (((w + 24.0) / (220.0 + 24.0)).floor() as usize).max(1);
            s.library_columns = cols;
        });

    for manga in page_items {
        grid_el = grid_el.child(manga_grid_card(s, &manga, kit, overlays));
    }

    content = content.child(grid_el);

    if s.page_count() > 1 {
        content = content.child(pagination_bar(s));
    }

    let scroll_live = s.library_scroll.clone();
    let viewport = col()
        .key("library-viewport")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .scroll(ScrollSpec::default())
        .on_scroll_offset(move |pos: ScrollPos| {
            scroll_live.set(pos.offset);
        })
        .child(content);

    scroll_bar(kit, "library-scroll-area", "library-scroll", viewport)
        .w_full()
        .grow(1.0)
        .min_h(0.0)
}

fn continue_banner(s: &AppState, manga: &MangaItem, chapter: &ChapterItem, page: usize) -> El {
    let fraction = s.progress_fraction(manga);
    let percent = (fraction * 100.0).round() as usize;
    let subtitle = tf3(
        LocKey::ContinueMeta,
        &chapter.title,
        page + 1,
        chapter.page_count().max(1),
    );

    let manga_clone = manga.clone();
    let chapter_clone = chapter.clone();

    let cover = el()
        .size(64.0, 92.0)
        .radius(8.0)
        .clip_rounded(8.0)
        .border(1.0, Theme::STROKE)
        .child(if let Some(src) = manga.cover_source() {
            thumbnail_image(Some(src), 320, SurfaceFit::Fill, 8.0, Some(&manga.title))
        } else {
            title_placeholder(&manga.title)
        });

    let info = col()
        .grow(1.0)
        .shrink()
        .min_w(0.0)
        .gap(6.0)
        .child(
            row()
                .gap(6.0)
                .items_center()
                .child(icon(&icons::BOLT, 11.0).color(Theme::ACCENT))
                .child(
                    text(t(LocKey::ContinueHeader))
                        .font(Theme::rounded_font(10.0, 700.0).tracking(1.4))
                        .color(Theme::ACCENT_SOFT),
                ),
        )
        .child(
            text(manga.title.clone())
                .font(Theme::rounded_font(17.0, 700.0))
                .color(Theme::TEXT_PRIMARY)
                .truncate()
                .help_when_truncated(manga.title.clone()),
        )
        .child(
            text(subtitle.clone())
                .font(Theme::ui_font(12.5, 500.0))
                .color(Theme::TEXT_SECONDARY)
                .truncate()
                .help_when_truncated(subtitle),
        )
        .child(
            row()
                .pt(2.0)
                .items_center()
                .gap(10.0)
                .child(progress_track(fraction, Some(200.0), 4.0))
                .child(
                    text(format!("{percent}%"))
                        .font(Theme::mono_font(11.0, 600.0))
                        .color(Theme::TEXT_TERTIARY),
                ),
        );

    let hovered = s.hovered_continue_banner;
    let action_pill = row()
        .px(14.0)
        .py(8.0)
        .radius(999.0)
        .scale(if hovered { 1.05 } else { 1.0 })
        .scale_motion(Theme::SPRING)
        .fill(Theme::ACCENT)
        .items_center()
        .gap(6.0)
        .child(
            text(t(LocKey::ContinueAction))
                .font(Theme::ui_font(12.0, 600.0))
                .color(Color::WHITE),
        )
        .child(icon(&icons::ARROW_RIGHT, 12.0).color(Color::WHITE));

    row()
        .key("continue-banner")
        .role("button")
        .label(format!("{}: {}", t(LocKey::ContinueHeader), manga.title))
        .focusable(true)
        .cursor(Cursor::Pointer)
        .w_full()
        .padding(16.0)
        .gap(18.0)
        .radius(14.0)
        .items_center()
        .motion(Theme::SPRING)
        .press_scale(0.992)
        .press_motion(
            Curve::tween(0.08, Easing::EASE_OUT),
            Curve::tween(0.14, Easing::EASE_OUT),
        )
        .transition(
            Transition::offset(0.0, 8.0)
                .combined(Transition::opacity())
                .springs(SpringPair::new(Theme::SPRING, Spring::smooth(0.18, 0.0))),
        )
        .linear_gradient(
            std::f32::consts::FRAC_PI_4,
            [(0.0, Theme::PANEL_STRONG), (1.0, Theme::PANEL)],
        )
        .hover(Theme::rgba(1.0, 1.0, 1.0, 0.03))
        .border(
            1.0,
            if hovered {
                Theme::ACCENT.alpha(0.45)
            } else {
                Theme::ACCENT.alpha(0.28)
            },
        )
        .on_hover_change(|s: &mut AppState, hovering, _tx| {
            s.hovered_continue_banner = hovering;
        })
        .on_press(move |s: &mut AppState| {
            s.open_reader(
                manga_clone.clone(),
                Some(chapter_clone.clone()),
                Some(page),
                false,
            );
        })
        .child(cover)
        .child(info)
        .child(action_pill)
}

fn manga_grid_card(s: &AppState, manga: &MangaItem, kit: &Kit, overlays: &mut Vec<El>) -> El {
    let id = manga.id.clone();
    let status = s.status_for(manga);
    let fraction = s.progress_fraction(manga);
    let is_selected = s.selected_manga_id.as_deref() == Some(id.as_str());
    let is_active = s.last_manga_id() == Some(id.as_str());
    let is_hovered = s.hovered_manga_id.as_deref() == Some(id.as_str());
    let menu_open = s
        .card_context_menu
        .as_ref()
        .is_some_and(|(mid, _)| mid == &id);

    let loc = Localization::current();
    let chapter_count = manga.chapter_count();
    let page_count = manga.page_count();
    let meta = format!(
        "{}  ·  {}",
        loc.counted(chapter_count, CountedNoun::Chapter, false),
        loc.counted(page_count, CountedNoun::Page, false),
    );

    let cover_inner = if let Some(src) = manga.cover_source() {
        thumbnail_image(Some(src), 560, SurfaceFit::Fill, 11.0, Some(&manga.title))
    } else {
        title_placeholder(&manga.title)
    };

    let mut cover = el()
        .w_full()
        .aspect_ratio(0.68)
        .radius(11.0)
        .clip_rounded(11.0)
        .motion(Theme::SPRING)
        .fill(Theme::PANEL)
        .border(
            if is_selected { 2.0 } else { 1.0 },
            if is_selected {
                Theme::ACCENT
            } else if is_active {
                Theme::ACCENT.alpha(0.55)
            } else if is_hovered {
                Theme::STROKE_STRONG
            } else {
                Theme::STROKE
            },
        )
        .shadow(
            if is_hovered { 12.0 } else { 6.0 },
            if is_hovered { 24.0 } else { 14.0 },
            Theme::rgba(0.0, 0.0, 0.0, if is_hovered { 0.42 } else { 0.25 }),
        )
        .child(cover_inner);

    if status != ReadingStatus::Unread || is_hovered || is_selected {
        cover = cover.child(
            el().key(format!("card-badge-{id}"))
                .pin(Some(9.0), Some(9.0), None, None)
                .transition(
                    Transition::opacity()
                        .springs(SpringPair::new(Theme::SNAPPY, Spring::smooth(0.14, 0.0))),
                )
                .child(status_badge(status)),
        );
    }

    if fraction > 0.0 {
        cover = cover.child(
            el().pin(Some(0.0), None, Some(0.0), Some(0.0))
                .px(10.0)
                .pt(18.0)
                .pb(10.0)
                .linear_gradient(
                    0.0,
                    [
                        (0.0, Color::TRANSPARENT),
                        (1.0, Theme::rgba(0.0, 0.0, 0.0, 0.78)),
                    ],
                )
                .child(progress_track(fraction, None, 3.5)),
        );
    }

    if is_hovered {
        let action_label = if status == ReadingStatus::Reading {
            t(LocKey::ContinueAction)
        } else {
            t(LocKey::Read)
        };
        cover = cover.child(
            el().key(format!("card-hover-{id}"))
                .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                .fill(Theme::rgba(0.0, 0.0, 0.0, 0.22))
                .center()
                .transition(
                    Transition::scale(0.94)
                        .combined(Transition::opacity())
                        .springs(SpringPair::new(Theme::SNAPPY, Spring::smooth(0.14, 0.0))),
                )
                .child(
                    row()
                        .px(13.0)
                        .py(7.0)
                        .gap(6.0)
                        .radius(999.0)
                        .fill(Theme::PANEL_STRONG.alpha(0.92))
                        .border(1.0, Theme::rgba(1.0, 1.0, 1.0, 0.22))
                        .items_center()
                        .child(icon(&icons::BOOK_FILL, 10.5).color(Color::WHITE))
                        .child(
                            text(action_label)
                                .font(Theme::ui_font(11.0, 600.0))
                                .color(Color::WHITE),
                        ),
                ),
        );
    }

    let id_hover = id.clone();
    let id_ctx = id.clone();
    let manga_open = manga.clone();

    let trigger = col()
        .key(format!("card-{id}"))
        .role("button")
        .label(manga.title.clone())
        .focusable(true)
        .cursor(Cursor::Pointer)
        .w_full()
        .gap(9.0)
        .scale(if is_hovered { 1.022 } else { 1.0 })
        .scale_motion(Theme::SPRING)
        .press_scale(0.985)
        .press_motion(
            Curve::tween(0.08, Easing::EASE_OUT),
            Curve::tween(0.14, Easing::EASE_OUT),
        )
        .on_hover_change(move |s: &mut AppState, hovered, _tx| {
            if hovered {
                s.hovered_manga_id = Some(id_hover.clone());
            } else if s.hovered_manga_id.as_deref() == Some(id_hover.as_str()) {
                s.hovered_manga_id = None;
            }
        })
        .on_press(move |s: &mut AppState| {
            s.selected_manga_id = Some(manga_open.id.clone());
            s.open_reader(manga_open.clone(), None, None, false);
        })
        .on_secondary_press(move |s: &mut AppState, press: PointerPress, _tx: &mut Tx| {
            s.close_menus();
            s.selected_manga_id = Some(id_ctx.clone());
            s.card_context_menu = Some((id_ctx.clone(), [press.x, press.y]));
        })
        .child(cover)
        .child(
            col()
                .w_full()
                .gap(2.0)
                .px(2.0)
                .child(
                    text(manga.title.clone())
                        .key(format!("card-title-{id}"))
                        .font(Theme::ui_font(13.5, 600.0))
                        .color(Theme::TEXT_PRIMARY)
                        .truncate()
                        .help_when_truncated(manga.title.clone()),
                )
                .child(
                    text(meta)
                        .font(Theme::ui_font(11.5, 400.0))
                        .color(Theme::TEXT_SECONDARY)
                        .truncate(),
                ),
        );

    let open_point = if menu_open {
        s.card_context_menu
            .as_ref()
            .map(|(_, pt)| PointerPress { x: pt[0], y: pt[1] })
    } else {
        None
    };

    if open_point.is_none() {
        return trigger;
    }

    let primary_label = if status == ReadingStatus::Reading {
        t(LocKey::ContinueAction)
    } else {
        t(LocKey::Read)
    };
    let manga_read = manga.clone();
    let manga_restart = manga.clone();
    let manga_mark = manga.clone();
    let finder_path = manga.container_path.clone();

    let mut menu = Menu::new(format!("card-ctx-{id}"))
        .standard()
        .open(true)
        .on_close(|s: &mut AppState| {
            s.card_context_menu = None;
            s.card_submenu_chapters_open = false;
            s.card_submenu_group_open = None;
        })
        .item(
            MenuItem::new(primary_label)
                .icon(&icons::BOOK_FILL)
                .on_select(move |s: &mut AppState| {
                    s.close_menus();
                    s.open_reader(manga_read.clone(), None, None, false);
                }),
        )
        .item(
            MenuItem::new(t(LocKey::Restart))
                .icon(&icons::REFRESH)
                .on_select(move |s: &mut AppState| {
                    s.close_menus();
                    s.restart_manga(manga_restart.clone());
                }),
        );

    if manga.chapters.len() > 1 {
        let entries = build_chapter_submenu_entries(s, manga);
        menu = menu.item(
            MenuItem::new(t(LocKey::ChaptersMenu))
                .icon(&icons::LIST_BULLET)
                .submenu(entries, s.card_submenu_chapters_open)
                .on_submenu(|s: &mut AppState, open| {
                    s.card_submenu_chapters_open = open;
                    if !open {
                        s.card_submenu_group_open = None;
                    }
                }),
        );
    }

    let is_completed = status == ReadingStatus::Completed;
    menu = menu
        .separator()
        .item(
            MenuItem::new(if is_completed {
                t(LocKey::MarkUnread)
            } else {
                t(LocKey::MarkRead)
            })
            .icon(&icons::CHECK_CIRCLE_FILL)
            .on_select_tx(move |s: &mut AppState, tx| {
                s.close_menus();
                s.set_manga_read(&manga_mark, !is_completed, tx);
            }),
        )
        .item(
            MenuItem::new(t(LocKey::RevealInFinder))
                .icon(&icons::FOLDER)
                .on_select_tx(move |s: &mut AppState, tx| {
                    s.close_menus();
                    s.reveal_path(&finder_path, tx);
                }),
        )
        .trigger(trigger);

    if let Some(p) = open_point {
        menu = menu.at(p.x, p.y);
    }
    menu.build(kit, overlays)
}

fn build_chapter_submenu_entries(s: &AppState, manga: &MangaItem) -> Vec<MenuEntry> {
    let groups = ChapterMenu::groups(&manga.chapters);
    if groups.len() <= 1 {
        return manga
            .chapters
            .iter()
            .map(|ch| chapter_menu_entry(manga, ch))
            .collect();
    }

    groups
        .into_iter()
        .enumerate()
        .map(|(gi, group)| {
            let group_label = tf2(LocKey::ChapterRange, group.lower_bound, group.upper_bound);
            let sub_entries: Vec<MenuEntry> = group
                .chapters
                .iter()
                .map(|ch| chapter_menu_entry(manga, ch))
                .collect();
            let is_open = s.card_submenu_group_open == Some(gi);
            MenuEntry::item(
                MenuItem::new(group_label)
                    .submenu(sub_entries, is_open)
                    .on_submenu(move |s: &mut AppState, open| {
                        s.card_submenu_group_open = if open { Some(gi) } else { None };
                    }),
            )
        })
        .collect()
}

fn chapter_menu_entry(manga: &MangaItem, ch: &ChapterItem) -> MenuEntry {
    let m = manga.clone();
    let c = ch.clone();
    MenuEntry::item(
        MenuItem::new(ch.title.clone()).on_select(move |s: &mut AppState| {
            s.close_menus();
            s.open_reader(m.clone(), Some(c.clone()), None, false);
        }),
    )
}

fn pagination_bar(s: &AppState) -> El {
    let current = s.current_page();
    let total = s.page_count();
    let can_prev = current > 0;
    let can_next = current + 1 < total;

    row()
        .key("library-pagination")
        .w_full()
        .pt(8.0)
        .items_center()
        .child(
            text(s.page_range_text())
                .font(Theme::mono_font(11.5, 500.0))
                .color(Theme::TEXT_TERTIARY),
        )
        .child(spacer())
        .child(
            row()
                .gap(8.0)
                .items_center()
                .child(page_nav_button(
                    "page-prev",
                    &icons::CHEVRON_LEFT,
                    t(LocKey::PreviousPage),
                    can_prev,
                    |s| s.previous_page(),
                ))
                .child(
                    text(format!("{} / {}", current + 1, total))
                        .font(Theme::mono_font(11.5, 500.0))
                        .color(Theme::TEXT_SECONDARY),
                )
                .child(page_nav_button(
                    "page-next",
                    &icons::CHEVRON_RIGHT,
                    t(LocKey::NextPage),
                    can_next,
                    |s| s.next_page(),
                )),
        )
}

fn page_nav_button(
    key: &'static str,
    ic: &'static rune::Icon,
    label: &str,
    enabled: bool,
    on_press: fn(&mut AppState),
) -> El {
    let mut btn = el()
        .key(key)
        .role("button")
        .label(label)
        .size(28.0, 28.0)
        .radius(7.0)
        .center()
        .fill(Theme::PANEL)
        .border(1.0, Theme::STROKE)
        .opacity(if enabled { 1.0 } else { 0.35 })
        .disabled(!enabled)
        .child(icon(ic, 12.0).color(Theme::TEXT_SECONDARY));
    if enabled {
        btn = btn
            .focusable(true)
            .cursor(Cursor::Pointer)
            .hover(Theme::rgba(1.0, 1.0, 1.0, 0.06))
            .on_press(on_press);
    }
    btn
}

fn empty_collection_view() -> El {
    el().key("library-empty").w_full().grow(1.0).center().child(
        col()
            .max_w(360.0)
            .items_center()
            .gap(12.0)
            .child(
                el().size(52.0, 52.0)
                    .radius(14.0)
                    .center()
                    .fill(Theme::PANEL)
                    .border(1.0, Theme::STROKE)
                    .child(icon(&icons::PHOTO_STACK, 22.0).color(Theme::TEXT_TERTIARY)),
            )
            .child(
                text(t(LocKey::EmptyNoManga))
                    .font(Theme::rounded_font(16.0, 700.0))
                    .color(Theme::TEXT_PRIMARY),
            )
            .child(
                text(t(LocKey::EmptyAddFolders))
                    .font(Theme::ui_font(13.0, 400.0).lh(19.0))
                    .color(Theme::TEXT_SECONDARY)
                    .align(Align::Center)
                    .wrap(),
            )
            .child(el().pt(4.0).child(secondary_button(
                "empty-refresh",
                t(LocKey::Refresh),
                |s, _tx| s.refresh(),
            ))),
    )
}

fn no_search_results_view(s: &AppState) -> El {
    let query = s.search_edit.text.trim();
    let msg = if !query.is_empty() {
        tf1(LocKey::SearchQuote, query)
    } else {
        t(LocKey::TryAnotherQuery).to_string()
    };

    el().key("library-no-results")
        .w_full()
        .grow(1.0)
        .center()
        .child(
            col()
                .max_w(360.0)
                .items_center()
                .gap(12.0)
                .child(
                    el().size(52.0, 52.0)
                        .radius(14.0)
                        .center()
                        .fill(Theme::PANEL)
                        .border(1.0, Theme::STROKE)
                        .child(icon(&icons::SEARCH, 20.0).color(Theme::TEXT_TERTIARY)),
                )
                .child(
                    text(t(LocKey::NothingFound))
                        .font(Theme::rounded_font(16.0, 700.0))
                        .color(Theme::TEXT_PRIMARY),
                )
                .child(
                    text(msg)
                        .font(Theme::ui_font(13.0, 400.0).lh(19.0))
                        .color(Theme::TEXT_SECONDARY)
                        .align(Align::Center)
                        .wrap(),
                )
                .child(el().pt(4.0).child(secondary_button(
                    "reset-filters",
                    t(LocKey::ResetFilters),
                    |s, _tx| s.clear_filters(),
                ))),
        )
}

fn loading_collection_view() -> El {
    el().key("library-loading")
        .w_full()
        .grow(1.0)
        .center()
        .child(
            col()
                .items_center()
                .gap(12.0)
                .child(icon(&icons::BOOK_CLOSED, 26.0).color(Theme::ACCENT_SOFT))
                .child(
                    text(t(LocKey::ScanningCollection))
                        .font(Theme::ui_font(13.0, 500.0))
                        .color(Theme::TEXT_SECONDARY),
                ),
        )
}

fn unavailable_collection_view(collection: &MangaCollection) -> El {
    let finder_path = collection.directory_path.clone();
    let display_path = collection.directory_path.display().to_string();

    el().key("library-unavailable")
        .w_full()
        .grow(1.0)
        .center()
        .child(
            col()
                .max_w(420.0)
                .items_center()
                .gap(14.0)
                .child(
                    el().size(56.0, 56.0)
                        .radius(16.0)
                        .center()
                        .fill(Theme::PANEL)
                        .border(1.0, Theme::ACCENT.alpha(0.35))
                        .child(icon(&icons::FOLDER_QUESTION, 24.0).color(Theme::ACCENT_SOFT)),
                )
                .child(
                    text(t(LocKey::UnavailableCollectionTitle))
                        .font(Theme::rounded_font(17.0, 700.0))
                        .color(Theme::TEXT_PRIMARY),
                )
                .child(
                    text(display_path)
                        .font(Theme::mono_font(11.5, 400.0))
                        .color(Theme::TEXT_TERTIARY)
                        .align(Align::Center)
                        .wrap(),
                )
                .child(
                    row()
                        .pt(4.0)
                        .gap(10.0)
                        .items_center()
                        .child(secondary_button(
                            "unavail-check",
                            t(LocKey::CheckAgain),
                            |s, _tx| s.refresh(),
                        ))
                        .child(secondary_button(
                            "unavail-finder",
                            t(LocKey::RevealInFinder),
                            move |s, tx| s.reveal_path(&finder_path, tx),
                        ))
                        .child(secondary_button(
                            "unavail-remove",
                            t(LocKey::RemoveFromApp),
                            |s, _tx| s.remove_selected_collection(),
                        )),
                ),
        )
}

fn sort_loc_key(sort: LibrarySort) -> LocKey {
    match sort {
        LibrarySort::Name => LocKey::SortName,
        LibrarySort::DateAdded => LocKey::SortDateAdded,
        LibrarySort::DateModified => LocKey::SortDateModified,
        LibrarySort::Recent => LocKey::SortRecent,
        LibrarySort::ChapterCount => LocKey::SortChapters,
        LibrarySort::PageCount => LocKey::SortPages,
        LibrarySort::Progress => LocKey::SortProgress,
    }
}
