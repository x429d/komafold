use crate::core::localization::{CountedNoun, LocKey, Localization, t};
use crate::state::AppState;
use crate::state::reading_session::ReadingSession;
use crate::ui::theme::{Theme, icons};
use rune::{
    Color, Cursor, El, ScrollSpec, Spring, SpringPair, Transition, col, el, icon, row, spacer,
    text, text_input,
};
use rune_kit::{Kit, scroll_bar};

pub fn chapter_picker_overlay(s: &AppState, session: &ReadingSession, kit: &Kit) -> Option<El> {
    if !session.is_chapter_picker_visible {
        return None;
    }

    let loc = Localization::current();
    let entries = session.chapter_entries();
    let progress = s.progress_map().and_then(|map| map.get(&session.manga.id));

    let header = row()
        .w_full()
        .items_center()
        .child(
            text(t(LocKey::ChapterPickerTitle))
                .font(Theme::rounded_font(16.0, 700.0))
                .color(Theme::TEXT_PRIMARY),
        )
        .child(spacer())
        .child(
            el().key("chapter-picker-close")
                .role("button")
                .label(t(LocKey::HelpClose))
                .focusable(true)
                .cursor(Cursor::Pointer)
                .size(26.0, 26.0)
                .radius(7.0)
                .center()
                .fill(Theme::rgba(1.0, 1.0, 1.0, 0.06))
                .hover(Theme::rgba(1.0, 1.0, 1.0, 0.12))
                .on_press(|s: &mut AppState| {
                    if let Some(r) = &mut s.reading {
                        r.hide_chapter_picker();
                    }
                })
                .child(icon(&icons::CLOSE, 10.0).color(Theme::TEXT_SECONDARY)),
        );

    let search = row()
        .w_full()
        .h(34.0)
        .px(10.0)
        .gap(8.0)
        .radius(9.0)
        .items_center()
        .fill(Theme::BACKGROUND_DEEP)
        .border(1.0, Theme::STROKE)
        .child(icon(&icons::SEARCH, 12.0).color(Theme::TEXT_TERTIARY))
        .child(
            text_input(&session.chapter_query_edit, Theme::ui_font(13.0, 400.0))
                .single_line()
                .key("chapter-picker-search")
                .label(t(LocKey::ChapterPickerSearch))
                .grow(1.0)
                .shrink()
                .min_w(0.0)
                .color(Theme::TEXT_PRIMARY)
                .placeholder(t(LocKey::ChapterPickerSearch), Theme::TEXT_TERTIARY)
                .caret(Theme::ACCENT, Theme::ACCENT.alpha(0.28))
                .on_edit(|s: &mut AppState| match &mut s.reading {
                    Some(r) => &mut r.chapter_query_edit,
                    None => &mut s.fallback_edit,
                })
                .on_submit(|s: &mut AppState, tx| {
                    let first = s
                        .reading
                        .as_ref()
                        .and_then(|r| r.chapter_entries().into_iter().next())
                        .map(|e| e.chapter);
                    if let Some(ch) = first {
                        s.reader_open_chapter(ch, tx);
                    }
                }),
        );

    let list_body = if entries.is_empty() {
        el().w_full().grow(1.0).center().child(
            text(t(LocKey::ChapterPickerEmpty))
                .font(Theme::ui_font(13.0, 500.0))
                .color(Theme::TEXT_TERTIARY),
        )
    } else {
        let mut rows_col = col().w_full().gap(3.0).pr(6.0);
        for entry in &entries {
            let is_current = entry.chapter.id == session.chapter.id;
            let is_completed = session.is_chapter_completed(&entry.chapter, progress);
            let page_count = loc.counted(entry.chapter.page_count(), CountedNoun::Page, false);
            let ch = entry.chapter.clone();

            rows_col = rows_col.child(
                row()
                    .key(format!("ch-pick-{}", entry.chapter.id))
                    .role("button")
                    .label(entry.chapter.title.clone())
                    .focusable(true)
                    .cursor(Cursor::Pointer)
                    .w_full()
                    .px(10.0)
                    .py(8.0)
                    .gap(10.0)
                    .radius(8.0)
                    .items_center()
                    .fill(if is_current {
                        Theme::ACCENT.alpha(0.16)
                    } else {
                        Color::TRANSPARENT
                    })
                    .hover(if is_current {
                        Theme::ACCENT.alpha(0.20)
                    } else {
                        Theme::rgba(1.0, 1.0, 1.0, 0.05)
                    })
                    .border(
                        1.0,
                        if is_current {
                            Theme::ACCENT.alpha(0.45)
                        } else {
                            Color::TRANSPARENT
                        },
                    )
                    .on_press_tx(move |s: &mut AppState, tx| {
                        s.reader_open_chapter(ch.clone(), tx);
                    })
                    .child(
                        text(format!("{:02}", entry.index + 1))
                            .font(Theme::mono_font(11.0, 600.0))
                            .color(if is_current {
                                Theme::ACCENT_SOFT
                            } else {
                                Theme::TEXT_TERTIARY
                            }),
                    )
                    .child(
                        text(entry.chapter.title.clone())
                            .font(Theme::ui_font(13.0, if is_current { 600.0 } else { 500.0 }))
                            .color(Theme::TEXT_PRIMARY)
                            .truncate()
                            .grow(1.0)
                            .shrink()
                            .min_w(0.0)
                            .help_when_truncated(entry.chapter.title.clone()),
                    )
                    .child(
                        text(page_count)
                            .font(Theme::mono_font(11.0, 500.0))
                            .color(Theme::TEXT_TERTIARY),
                    )
                    .child(if is_completed {
                        icon(&icons::CHECK_CIRCLE_FILL, 13.0).color(Theme::MINT)
                    } else {
                        el().w(13.0)
                    }),
            );
        }
        let vp = col()
            .key("chapter-picker-scroll")
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .scroll(ScrollSpec::default())
            .child(rows_col);
        scroll_bar(kit, "chapter-picker-sb-area", "chapter-picker-sb", vp)
            .w_full()
            .grow(1.0)
            .min_h(0.0)
    };

    let footer = row()
        .w_full()
        .items_center()
        .child(
            text(t(LocKey::ChapterPickerFooter))
                .font(Theme::mono_font(11.0, 500.0))
                .color(Theme::TEXT_TERTIARY),
        )
        .child(spacer())
        .child(keycap("Esc"));

    let card = col()
        .key("chapter-picker-card")
        .w(440.0)
        .h(520.0)
        .padding(18.0)
        .gap(12.0)
        .radius(16.0)
        .backdrop_blur(26.0)
        .fill(Theme::PANEL_STRONG.alpha(0.95))
        .border(1.0, Theme::STROKE_STRONG)
        .shadow(18.0, 44.0, Theme::rgba(0.0, 0.0, 0.0, 0.72))
        .transition(
            Transition::scale(0.96)
                .combined(Transition::opacity())
                .springs(SpringPair::new(
                    Spring::smooth(0.16, 0.0),
                    Spring::smooth(0.12, 0.0),
                )),
        )
        .modal_tx(true, |s: &mut AppState, _tx| {
            if let Some(r) = &mut s.reading {
                r.hide_chapter_picker();
            }
        })
        .child(header)
        .child(search)
        .child(list_body)
        .child(footer);

    Some(
        el().key("chapter-picker-backdrop")
            .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
            .fill(Theme::rgba(0.0, 0.0, 0.0, 0.50))
            .transition(Transition::opacity().springs(SpringPair::new(
                Spring::smooth(0.14, 0.0),
                Spring::smooth(0.12, 0.0),
            )))
            .center()
            .child(card),
    )
}

pub fn reader_shortcuts_overlay(session: &ReadingSession) -> Option<El> {
    if !session.is_help_visible {
        return None;
    }

    let keyboard_rows: &[(&str, LocKey)] = &[
        ("← / →  ·  A / D", LocKey::HelpPageBackForward),
        ("Space", LocKey::HelpScreenForward),
        ("Shift Space", LocKey::HelpScreenBackward),
        ("↑ / ↓  ·  W / S", LocKey::HelpScrollWebtoon),
        ("Home / End", LocKey::HelpFirstLastPage),
        ("[ / ]", LocKey::HelpChapterBackForward),
        ("L", LocKey::HelpChapterList),
        ("1 · 2 · 3", LocKey::HelpLayoutModes),
        ("H · W · O", LocKey::HelpFitModes),
        ("T", LocKey::HelpDirection),
        ("C", LocKey::HelpCoverOffset),
        ("+ / − / 0", LocKey::HelpZoom),
        ("G", LocKey::HelpGoToPage),
        ("F", LocKey::HelpFullScreen),
        ("?", LocKey::HelpThisSheet),
        ("Esc", LocKey::HelpToLibrary),
    ];

    let mouse_rows: &[(&str, LocKey)] = &[
        (t(LocKey::HelpClickSides), LocKey::HelpDoubleClickCenter),
        (t(LocKey::HelpSmartZoom), LocKey::HelpDoubleClickCenter),
        (t(LocKey::HelpWheel), LocKey::HelpWheelAction),
        (t(LocKey::HelpCommandWheel), LocKey::HelpZoomToCursor),
        (t(LocKey::HelpDrag), LocKey::HelpDragAction),
        (t(LocKey::HelpPinch), LocKey::HelpPinchAction),
        (
            t(LocKey::HelpTwoFingerSwipe),
            LocKey::HelpTwoFingerSwipeAction,
        ),
        (t(LocKey::HelpSideButtons), LocKey::HelpPageBackForward),
        (t(LocKey::HelpRightClick), LocKey::HelpCommandMenu),
        (t(LocKey::HelpLeftEdge), LocKey::HelpLeftEdgeAction),
    ];

    let mut kb_col = col().grow(1.0).min_w(0.0).gap(7.0).child(
        row()
            .gap(6.0)
            .items_center()
            .pb(4.0)
            .child(icon(&icons::KEYBOARD, 13.0).color(Theme::ACCENT_SOFT))
            .child(
                text(t(LocKey::HelpKeyboard))
                    .font(Theme::rounded_font(12.5, 700.0))
                    .color(Theme::TEXT_PRIMARY),
            ),
    );
    for (keys, desc) in keyboard_rows {
        kb_col = kb_col.child(shortcut_row(keys, t(*desc)));
    }

    let mut ms_col = col().grow(1.0).min_w(0.0).gap(7.0).child(
        row()
            .gap(6.0)
            .items_center()
            .pb(4.0)
            .child(icon(&icons::MOUSE, 13.0).color(Theme::MINT))
            .child(
                text(t(LocKey::HelpMouse))
                    .font(Theme::rounded_font(12.5, 700.0))
                    .color(Theme::TEXT_PRIMARY),
            ),
    );
    for (i, (trigger, desc)) in mouse_rows.iter().enumerate() {
        let label = if i == 0 {
            t(LocKey::HelpPageBackForward)
        } else if i == 1 {
            t(LocKey::HelpSmartZoom)
        } else {
            t(*desc)
        };
        let key_str = if i == 1 {
            t(LocKey::HelpDoubleClickCenter)
        } else {
            *trigger
        };
        ms_col = ms_col.child(shortcut_row(key_str, label));
    }

    let card = col()
        .key("shortcuts-card")
        .w(760.0)
        .padding(22.0)
        .gap(16.0)
        .radius(16.0)
        .backdrop_blur(26.0)
        .fill(Theme::PANEL_STRONG.alpha(0.95))
        .border(1.0, Theme::STROKE_STRONG)
        .shadow(18.0, 44.0, Theme::rgba(0.0, 0.0, 0.0, 0.72))
        .transition(
            Transition::scale(0.96)
                .combined(Transition::opacity())
                .springs(SpringPair::new(
                    Spring::smooth(0.18, 0.0),
                    Spring::smooth(0.14, 0.0),
                )),
        )
        .modal_tx(true, |s: &mut AppState, _tx| {
            if let Some(r) = &mut s.reading {
                r.hide_help();
            }
        })
        .child(
            row()
                .w_full()
                .items_center()
                .child(
                    col()
                        .gap(2.0)
                        .child(
                            text(t(LocKey::HelpTitle))
                                .font(Theme::rounded_font(17.0, 700.0))
                                .color(Theme::TEXT_PRIMARY),
                        )
                        .child(
                            text(t(LocKey::HelpSubtitle))
                                .font(Theme::ui_font(12.0, 400.0))
                                .color(Theme::TEXT_TERTIARY),
                        ),
                )
                .child(spacer())
                .child(
                    el().key("shortcuts-close")
                        .role("button")
                        .label(t(LocKey::HelpClose))
                        .focusable(true)
                        .cursor(Cursor::Pointer)
                        .size(28.0, 28.0)
                        .radius(7.0)
                        .center()
                        .fill(Theme::rgba(1.0, 1.0, 1.0, 0.06))
                        .hover(Theme::rgba(1.0, 1.0, 1.0, 0.12))
                        .on_press(|s: &mut AppState| {
                            if let Some(r) = &mut s.reading {
                                r.hide_help();
                            }
                        })
                        .child(icon(&icons::CLOSE, 10.5).color(Theme::TEXT_SECONDARY)),
                ),
        )
        .child(row().w_full().gap(24.0).child(kb_col).child(ms_col))
        .child(
            row()
                .w_full()
                .pt(4.0)
                .items_center()
                .child(
                    text(t(LocKey::HelpFooter))
                        .font(Theme::ui_font(11.5, 400.0))
                        .color(Theme::TEXT_TERTIARY),
                )
                .child(spacer())
                .child(keycap("? / Esc")),
        );

    Some(
        el().key("shortcuts-backdrop")
            .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
            .fill(Theme::rgba(0.0, 0.0, 0.0, 0.55))
            .transition(Transition::opacity().springs(SpringPair::new(
                Spring::smooth(0.14, 0.0),
                Spring::smooth(0.12, 0.0),
            )))
            .center()
            .child(card),
    )
}

pub fn reader_page_entry_overlay(session: &ReadingSession) -> Option<El> {
    if !session.is_page_entry_visible {
        return None;
    }
    let total = session.total_pages();

    let pill = col()
        .key("page-entry-card")
        .w(290.0)
        .padding(14.0)
        .gap(8.0)
        .radius(14.0)
        .backdrop_blur(24.0)
        .fill(Theme::PANEL_STRONG.alpha(0.95))
        .border(1.0, Theme::ACCENT.alpha(0.45))
        .shadow(14.0, 32.0, Theme::rgba(0.0, 0.0, 0.0, 0.70))
        .transition(
            Transition::offset(0.0, -10.0)
                .combined(Transition::scale(0.97))
                .combined(Transition::opacity())
                .springs(SpringPair::new(
                    Spring::smooth(0.16, 0.0),
                    Spring::smooth(0.12, 0.0),
                )),
        )
        .modal_tx(true, |s: &mut AppState, _tx| {
            if let Some(r) = &mut s.reading {
                r.cancel_page_entry();
            }
        })
        .child(
            row()
                .w_full()
                .items_center()
                .gap(8.0)
                .child(
                    text(t(LocKey::GoToPage))
                        .font(Theme::ui_font(12.5, 600.0))
                        .color(Theme::TEXT_PRIMARY),
                )
                .child(
                    row()
                        .grow(1.0)
                        .h(30.0)
                        .px(9.0)
                        .radius(7.0)
                        .items_center()
                        .fill(Theme::BACKGROUND_DEEP)
                        .border(1.0, Theme::STROKE_STRONG)
                        .child(
                            text_input(&session.page_entry_edit, Theme::mono_font(13.0, 600.0))
                                .single_line()
                                .key("page-entry-input")
                                .label(t(LocKey::GoToPage))
                                .grow(1.0)
                                .shrink()
                                .min_w(0.0)
                                .color(Theme::TEXT_PRIMARY)
                                .placeholder("1", Theme::TEXT_TERTIARY)
                                .caret(Theme::ACCENT, Theme::ACCENT.alpha(0.28))
                                .on_edit(|s: &mut AppState| match &mut s.reading {
                                    Some(r) => &mut r.page_entry_edit,
                                    None => &mut s.fallback_edit,
                                })
                                .on_submit(|s: &mut AppState, tx| {
                                    if let Some(r) = &mut s.reading {
                                        r.commit_page_entry(tx);
                                    }
                                }),
                        ),
                )
                .child(
                    text(format!("/ {total}"))
                        .font(Theme::mono_font(12.0, 500.0))
                        .color(Theme::TEXT_SECONDARY),
                ),
        )
        .child(
            text(t(LocKey::PageEntryHint))
                .font(Theme::ui_font(11.0, 400.0))
                .color(Theme::TEXT_TERTIARY),
        );

    Some(
        col()
            .key("page-entry-backdrop")
            .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
            .fill(Theme::rgba(0.0, 0.0, 0.0, 0.30))
            .transition(Transition::opacity().springs(SpringPair::new(
                Spring::smooth(0.14, 0.0),
                Spring::smooth(0.12, 0.0),
            )))
            .items_center()
            .pt(90.0)
            .child(pill),
    )
}

fn shortcut_row(key_str: &str, desc: &str) -> El {
    row()
        .w_full()
        .items_center()
        .gap(10.0)
        .child(keycap(key_str))
        .child(
            text(desc)
                .font(Theme::ui_font(12.0, 400.0))
                .color(Theme::TEXT_SECONDARY)
                .truncate()
                .grow(1.0)
                .shrink()
                .min_w(0.0),
        )
}

fn keycap(label: &str) -> El {
    el().px(7.0)
        .py(3.0)
        .radius(6.0)
        .fill(Theme::BACKGROUND_DEEP)
        .border(1.0, Theme::STROKE_STRONG)
        .child(
            text(label)
                .font(Theme::mono_font(10.5, 600.0))
                .color(Theme::TEXT_PRIMARY),
        )
}
