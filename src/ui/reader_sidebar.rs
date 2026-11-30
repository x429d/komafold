use crate::core::image_pipeline::{ThumbnailProvider, ThumbnailState};
use crate::core::localization::{LocKey, t};
use crate::models::{FitMode, LayoutMode, ReadingDirection};
use crate::state::AppState;
use crate::state::reading_session::ReadingSession;
use crate::ui::theme::{Theme, icons, window_traffic_lights};
use rune::{
    Align, Color, Cursor, Cx, Drag, El, Icon, Phase, PointerEvent, Spring, SpringPair, SurfaceFit,
    Transition, Tx, col, el, icon, row, spacer, text,
};

pub const SIDEBAR_WIDTH: f32 = 250.0;

pub fn reader_sidebar(s: &AppState, session: &ReadingSession, cx: &Cx<AppState>) -> El {
    let is_full_screen = cx.is_full_screen();
    let insets = cx.chrome_insets();
    let header_h = if cfg!(target_os = "macos") {
        if is_full_screen { 16.0 } else { 52.0 }
    } else if insets.leading > 0.0 && !is_full_screen {
        insets.height.max(44.0)
    } else {
        16.0
    };

    let mut header = row()
        .key("reader-sidebar-header")
        .w_full()
        .h(header_h)
        .items_center()
        .window_drag();
    if cfg!(target_os = "macos") && !is_full_screen {
        header = header.child(el().pl(30.0).child(window_traffic_lights(false)));
    }

    let mut controls = col()
        .w_full()
        .px(14.0)
        .pb(16.0)
        .gap(14.0)
        .child(top_row(session))
        .child(chapter_row(s, session))
        .child(scrubber_section(session))
        .child(layout_section(session))
        .child(fit_section(session));

    if session.layout_mode != LayoutMode::Webtoon {
        controls = controls.child(direction_and_cover_row(session));
    }

    controls = controls.child(zoom_and_footer_row(session, is_full_screen));

    col()
        .key("reader-sidebar")
        .w(SIDEBAR_WIDTH)
        .h_full()
        .fill(Theme::BACKGROUND_DEEP)
        .border_sides([0.0, 1.0, 0.0, 0.0], Theme::STROKE)
        .shadow(8.0, 22.0, Theme::rgba(0.0, 0.0, 0.0, 0.48))
        .on_hover_change(|s: &mut AppState, hovering, tx| {
            let mut visibility_changed = false;
            if let Some(r) = &mut s.reading {
                visibility_changed = r.chrome.set_side_hovered(hovering, tx);
            }
            if !visibility_changed {
                tx.live_only();
            }
        })
        .on_background_press(|_s: &mut AppState| {})
        .child(header)
        .child(controls)
}

fn top_row(session: &ReadingSession) -> El {
    row()
        .w_full()
        .items_center()
        .gap(8.0)
        .child(
            el().key("reader-back")
                .role("button")
                .label(t(LocKey::BackToLibraryHelp))
                .help(t(LocKey::BackToLibraryHelp))
                .focusable(true)
                .cursor(Cursor::Pointer)
                .px(9.0)
                .py(5.0)
                .radius(8.0)
                .press_scale(0.97)
                .press_motion(Theme::SNAPPY, Theme::SNAPPY)
                .fill(Theme::rgba(1.0, 1.0, 1.0, 0.06))
                .hover(Theme::rgba(1.0, 1.0, 1.0, 0.11))
                .border(1.0, Theme::STROKE)
                .on_press(|s: &mut AppState| s.close_reader())
                .child(
                    row()
                        .gap(5.0)
                        .items_center()
                        .a11y_hidden()
                        .child(icon(&icons::ARROW_LEFT, 11.0).color(Theme::TEXT_SECONDARY))
                        .child(
                            text(t(LocKey::Library))
                                .font(Theme::ui_font(11.5, 600.0))
                                .color(Theme::TEXT_PRIMARY),
                        )
                        .child(
                            text("Esc")
                                .font(Theme::mono_font(9.0, 600.0))
                                .color(Theme::TEXT_TERTIARY),
                        ),
                ),
        )
        .child(spacer())
        .child(
            text(session.manga.title.clone())
                .key("reader-sidebar-manga-title")
                .font(Theme::ui_font(11.5, 500.0))
                .color(Theme::TEXT_TERTIARY)
                .truncate()
                .shrink()
                .min_w(0.0)
                .py(4.0)
                .help_when_truncated(session.manga.title.clone()),
        )
}

fn chapter_row(s: &AppState, session: &ReadingSession) -> El {
    let can_prev = s
        .previous_reading_target(&session.manga.id, &session.chapter.id)
        .is_some();
    let can_next = s
        .next_reading_target(&session.manga.id, &session.chapter.id)
        .is_some();

    col().w_full().gap(6.0).child(
        row()
            .w_full()
            .gap(6.0)
            .items_center()
            .child(
                el().key("sidebar-chapter-picker")
                    .role("button")
                    .label(t(LocKey::ChapterPickerHelp))
                    .help(t(LocKey::ChapterPickerHelp))
                    .focusable(true)
                    .cursor(Cursor::Pointer)
                    .grow(1.0)
                    .shrink()
                    .min_w(0.0)
                    .px(9.0)
                    .py(6.0)
                    .radius(8.0)
                    .press_scale(0.98)
                    .press_motion(Theme::SNAPPY, Theme::SNAPPY)
                    .fill(Theme::rgba(1.0, 1.0, 1.0, 0.05))
                    .hover(Theme::rgba(1.0, 1.0, 1.0, 0.10))
                    .border(1.0, Theme::STROKE)
                    .on_press_tx(|s: &mut AppState, tx| {
                        if let Some(r) = &mut s.reading {
                            r.toggle_chapter_picker(tx);
                        }
                    })
                    .child(
                        row()
                            .w_full()
                            .items_center()
                            .gap(6.0)
                            .a11y_hidden()
                            .child(
                                text(session.chapter.title.clone())
                                    .key("reader-sidebar-chapter-title")
                                    .font(Theme::ui_font(12.5, 600.0))
                                    .color(Theme::TEXT_PRIMARY)
                                    .truncate()
                                    .grow(1.0)
                                    .shrink()
                                    .min_w(0.0)
                                    .help_when_truncated(session.chapter.title.clone()),
                            )
                            .child(icon(&icons::CHEVRON_UP_DOWN, 11.0).color(Theme::TEXT_TERTIARY)),
                    ),
            )
            .child(small_icon_btn(
                "sidebar-prev-ch",
                &icons::BACKWARD_END,
                t(LocKey::PreviousChapterHelp),
                can_prev,
                |s, tx| s.reader_previous_chapter(tx),
            ))
            .child(small_icon_btn(
                "sidebar-next-ch",
                &icons::FORWARD_END,
                t(LocKey::NextChapterHelp),
                can_next,
                |s, tx| s.reader_next_chapter(tx),
            )),
    )
}

fn scrubber_section(session: &ReadingSession) -> El {
    let total = session.total_pages();
    let current = session.current_page_index;
    let max_idx = total.saturating_sub(1).max(1) as f32;
    let progress = if total <= 1 {
        0.0
    } else {
        (current as f32 / max_idx).clamp(0.0, 1.0)
    };
    let track_w = SIDEBAR_WIDTH - 28.0;

    let mut preview = None;
    if (session.scrubber_hovering || session.scrubber_dragging)
        && total > 0
        && let Some(hx) = session.scrubber_hover_x
    {
        let frac = (hx / track_w).clamp(0.0, 1.0);
        let preview_idx =
            ((frac * (total.saturating_sub(1) as f32)).round() as usize).min(total - 1);
        preview = Some((preview_idx, hx));
    }

    let mut track = el()
        .key("page-scrubber")
        .role("slider")
        .label(t(LocKey::Page))
        .focusable(false)
        .cursor(Cursor::Pointer)
        .w(track_w)
        .h(22.0)
        .on_hover_change(|s: &mut AppState, hovered, _tx| {
            if let Some(r) = &mut s.reading {
                r.scrubber_hovering = hovered;
                if !hovered && !r.scrubber_dragging {
                    r.scrubber_hover_x = None;
                }
            }
        })
        .on_pointer_move_local(move |s: &mut AppState, ev: PointerEvent, _tx| {
            if let Some(r) = &mut s.reading {
                r.scrubber_hover_x = Some(ev.x.clamp(0.0, track_w));
            }
        })
        .on_drag(move |s: &mut AppState, d: &mut Drag, tx| {
            if let Some(r) = &mut s.reading {
                let total = r.total_pages();
                if total == 0 {
                    return;
                }
                let x = d.x.clamp(0.0, track_w);
                r.scrubber_hover_x = Some(x);
                match d.phase {
                    Phase::Down | Phase::Move => {
                        r.scrubber_dragging = true;
                        let frac = (x / track_w).clamp(0.0, 1.0);
                        let page = ((frac * total.saturating_sub(1) as f32).round() as usize)
                            .min(total - 1);
                        if page != r.current_page_index {
                            r.go_to_page(page, tx);
                        }
                    }
                    Phase::Up => {
                        r.scrubber_dragging = false;
                        if !r.scrubber_hovering {
                            r.scrubber_hover_x = None;
                        }
                    }
                }
            }
        })
        .child(
            // Inactive rail
            el().pin(Some(0.0), Some(9.0), Some(0.0), None)
                .h(4.0)
                .radius(2.0)
                .fill(Theme::rgba(1.0, 1.0, 1.0, 0.14)),
        )
        .child(
            // Active fill
            el().pin(Some(0.0), Some(9.0), None, None)
                .w((track_w * progress).max(4.0))
                .h(4.0)
                .radius(2.0)
                .linear_gradient(
                    std::f32::consts::FRAC_PI_2,
                    [(0.0, Theme::ACCENT_SOFT), (1.0, Theme::ACCENT)],
                ),
        )
        .child(
            // Thumb
            el().absolute((track_w * progress - 6.0).clamp(0.0, track_w - 12.0), 5.0)
                .size(12.0, 12.0)
                .radius(6.0)
                .scale(if session.scrubber_hovering || session.scrubber_dragging {
                    1.22
                } else {
                    1.0
                })
                .scale_motion(Theme::SNAPPY)
                .fill(Color::WHITE)
                .shadow(2.0, 6.0, Theme::rgba(0.0, 0.0, 0.0, 0.45)),
        );

    if let Some((p_idx, hx)) = preview
        && let Some(src) = session.chapter.pages.get(p_idx).map(|p| &p.source)
    {
        let card_w = 82.0;
        let card_h = 112.0;
        let left = (hx - card_w / 2.0).clamp(0.0, (track_w - card_w).max(0.0));
        let (pixels, thumb_state) = ThumbnailProvider::shared().request(src, 320);

        let thumb_inner = match thumb_state {
            ThumbnailState::Ready(_) => el().w_full().h_full().pixels_fit(&pixels, SurfaceFit::Fit),
            _ => el()
                .w_full()
                .h_full()
                .center()
                .child(icon(&icons::BOOK_CLOSED, 18.0).color(Theme::TEXT_TERTIARY)),
        };

        let preview_card = col()
            .key("scrubber-preview-card")
            .absolute(left, -(card_h + 10.0))
            .w(card_w)
            .padding(4.0)
            .gap(4.0)
            .radius(9.0)
            .fill(Theme::PANEL_STRONG)
            .border(1.0, Theme::STROKE_STRONG)
            .shadow(8.0, 20.0, Theme::rgba(0.0, 0.0, 0.0, 0.65))
            .transition(
                Transition::scale(0.94)
                    .combined(Transition::opacity())
                    .springs(SpringPair::new(Theme::SNAPPY, Spring::smooth(0.12, 0.0))),
            )
            .child(
                el().w_full()
                    .h(card_h - 24.0)
                    .radius(6.0)
                    .clip_rounded(6.0)
                    .fill(Theme::BACKGROUND_DEEP)
                    .child(thumb_inner),
            )
            .child(
                text(format!("{} / {}", p_idx + 1, total))
                    .font(Theme::mono_font(10.0, 600.0))
                    .color(Theme::TEXT_PRIMARY)
                    .w_full()
                    .align(Align::Center),
            );
        track = track.child(preview_card);
    }

    let is_rtl =
        session.direction == ReadingDirection::Rtl && session.layout_mode != LayoutMode::Webtoon;
    let can_back = session.current_page_index > 0 || session.spread_index > 0;
    let can_fwd = if session.layout_mode == LayoutMode::Webtoon {
        session.current_page_index + 1 < total
    } else {
        session.spread_index + 1 < session.spreads.len()
    };

    let nav_row = row()
        .w_full()
        .items_center()
        .gap(6.0)
        .child(small_icon_btn(
            "sidebar-left-nav",
            &icons::CHEVRON_LEFT,
            t(if is_rtl {
                LocKey::NextPageLeftHelp
            } else {
                LocKey::PreviousPageLeftHelp
            }),
            if is_rtl { can_fwd } else { can_back },
            move |s, tx| {
                s.reader_step(is_rtl, tx);
            },
        ))
        .child(
            el().key("sidebar-goto-page")
                .role("button")
                .label(t(LocKey::GoToPageHelp))
                .help(t(LocKey::GoToPageHelp))
                .focusable(true)
                .cursor(Cursor::Pointer)
                .grow(1.0)
                .py(4.0)
                .radius(6.0)
                .hover(Theme::rgba(1.0, 1.0, 1.0, 0.06))
                .on_press_tx(|s: &mut AppState, tx| {
                    if let Some(r) = &mut s.reading {
                        r.begin_page_entry(tx);
                    }
                })
                .child(
                    text(session.current_page_label())
                        .font(Theme::mono_font(11.5, 600.0))
                        .color(Theme::TEXT_PRIMARY)
                        .w_full()
                        .align(Align::Center),
                ),
        )
        .child(small_icon_btn(
            "sidebar-right-nav",
            &icons::CHEVRON_RIGHT,
            t(if is_rtl {
                LocKey::PreviousPageRightHelp
            } else {
                LocKey::NextPageRightHelp
            }),
            if is_rtl { can_back } else { can_fwd },
            move |s, tx| {
                s.reader_step(!is_rtl, tx);
            },
        ));

    col()
        .w_full()
        .gap(6.0)
        .child(
            text(t(LocKey::Page))
                .font(Theme::rounded_font(10.0, 700.0).tracking(1.1))
                .color(Theme::TEXT_TERTIARY),
        )
        .child(track)
        .child(nav_row)
}

fn layout_section(session: &ReadingSession) -> El {
    let mut segs = row()
        .w_full()
        .padding(3.0)
        .gap(3.0)
        .radius(9.0)
        .fill(Theme::rgba(0.0, 0.0, 0.0, 0.35))
        .border(1.0, Theme::STROKE);

    for mode in LayoutMode::ALL {
        let active = session.layout_mode == mode;
        let (ic, key) = match mode {
            LayoutMode::Single => (&icons::LAYOUT_SINGLE, LocKey::LayoutSingle),
            LayoutMode::Spread => (&icons::LAYOUT_SPREAD, LocKey::LayoutSpread),
            LayoutMode::Webtoon => (&icons::LAYOUT_WEBTOON, LocKey::LayoutWebtoon),
        };
        let label = t(key);
        let mut seg = el()
            .key(format!("mode-{:?}", mode))
            .role("button")
            .label(label)
            .help(label)
            .focusable(true)
            .cursor(Cursor::Pointer)
            .grow(1.0)
            .py(6.0)
            .radius(6.0)
            .center()
            .hover(if active {
                Color::TRANSPARENT
            } else {
                Theme::rgba(1.0, 1.0, 1.0, 0.05)
            })
            .on_press_tx(move |s: &mut AppState, tx| {
                if let Some(r) = &mut s.reading {
                    r.set_layout_mode(mode, &mut s.prefs, tx);
                }
            });
        if active {
            seg = seg.child(
                el().key("reader-layout-pill")
                    .matched("reader-layout-pill")
                    .matched_in_place()
                    .matched_motion(Theme::SNAPPY)
                    .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                    .radius(6.0)
                    .fill(Theme::PANEL_STRONG),
            );
        }
        segs = segs.child(
            seg.child(
                row()
                    .gap(4.0)
                    .items_center()
                    .a11y_hidden()
                    .child(icon(ic, 11.5).color(if active {
                        Theme::ACCENT
                    } else {
                        Theme::TEXT_SECONDARY
                    }))
                    .child(
                        text(label)
                            .font(Theme::ui_font(10.5, if active { 600.0 } else { 500.0 }))
                            .color(if active {
                                Theme::TEXT_PRIMARY
                            } else {
                                Theme::TEXT_SECONDARY
                            })
                            .truncate(),
                    ),
            ),
        );
    }

    col()
        .w_full()
        .gap(5.0)
        .child(section_label(t(LocKey::Mode)))
        .child(segs)
}

fn fit_section(session: &ReadingSession) -> El {
    let mut segs = row()
        .w_full()
        .padding(3.0)
        .gap(3.0)
        .radius(9.0)
        .fill(Theme::rgba(0.0, 0.0, 0.0, 0.35))
        .border(1.0, Theme::STROKE);

    for fit in FitMode::ALL {
        let active = session.fit_mode == fit;
        let label = t(match fit {
            FitMode::FitHeight => LocKey::FitHeightShort,
            FitMode::FitWidth => LocKey::FitWidthShort,
            FitMode::Original => LocKey::FitOriginal,
        });
        let full_label = t(match fit {
            FitMode::FitHeight => LocKey::FitHeight,
            FitMode::FitWidth => LocKey::FitWidth,
            FitMode::Original => LocKey::FitOriginal,
        });
        let mut seg = el()
            .key(format!("fit-{:?}", fit))
            .role("button")
            .label(full_label)
            .help(t(LocKey::FitModeHelp))
            .focusable(true)
            .cursor(Cursor::Pointer)
            .grow(1.0)
            .py(5.0)
            .radius(6.0)
            .center()
            .hover(if active {
                Color::TRANSPARENT
            } else {
                Theme::rgba(1.0, 1.0, 1.0, 0.05)
            })
            .on_press_tx(move |s: &mut AppState, tx| {
                if let Some(r) = &mut s.reading {
                    r.set_fit_mode(fit, &mut s.prefs, tx);
                }
            });
        if active {
            seg = seg.child(
                el().key("reader-fit-pill")
                    .matched("reader-fit-pill")
                    .matched_in_place()
                    .matched_motion(Theme::SNAPPY)
                    .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                    .radius(6.0)
                    .fill(Theme::PANEL_STRONG),
            );
        }
        segs = segs.child(
            seg.child(
                text(label)
                    .font(Theme::ui_font(11.0, if active { 600.0 } else { 500.0 }))
                    .color(if active {
                        Theme::TEXT_PRIMARY
                    } else {
                        Theme::TEXT_SECONDARY
                    })
                    .a11y_hidden(),
            ),
        );
    }

    col()
        .w_full()
        .gap(5.0)
        .child(section_label(t(LocKey::Fit)))
        .child(segs)
}

fn direction_and_cover_row(session: &ReadingSession) -> El {
    let dir = session.direction;
    let cover = session.cover_page_offset;

    let dir_pill = el()
        .key("sidebar-direction")
        .role("button")
        .label(t(LocKey::Direction))
        .focusable(true)
        .cursor(Cursor::Pointer)
        .grow(1.0)
        .py(6.0)
        .px(9.0)
        .radius(8.0)
        .fill(Theme::rgba(1.0, 1.0, 1.0, 0.05))
        .hover(Theme::rgba(1.0, 1.0, 1.0, 0.10))
        .border(1.0, Theme::STROKE)
        .on_press(|s: &mut AppState| {
            if let Some(r) = &mut s.reading {
                r.toggle_direction(&mut s.prefs);
            }
        })
        .child(
            row()
                .w_full()
                .items_center()
                .a11y_hidden()
                .child(
                    text(t(LocKey::Direction))
                        .font(Theme::ui_font(11.0, 500.0))
                        .color(Theme::TEXT_SECONDARY),
                )
                .child(spacer())
                .child(
                    text(dir.short_title())
                        .font(Theme::mono_font(11.0, 700.0))
                        .color(Theme::ACCENT_SOFT),
                ),
        );

    let mut r = row().w_full().gap(6.0).child(dir_pill);

    if session.layout_mode == LayoutMode::Spread {
        r = r.child(
            el().key("sidebar-cover-offset")
                .role("button")
                .label(t(LocKey::CoverOffset))
                .help(t(LocKey::CoverOffsetHelp))
                .focusable(true)
                .cursor(Cursor::Pointer)
                .px(9.0)
                .py(6.0)
                .radius(8.0)
                .fill(if cover {
                    Theme::ACCENT.alpha(0.18)
                } else {
                    Theme::rgba(1.0, 1.0, 1.0, 0.05)
                })
                .border(
                    1.0,
                    if cover {
                        Theme::ACCENT.alpha(0.50)
                    } else {
                        Theme::STROKE
                    },
                )
                .on_press(|s: &mut AppState| {
                    if let Some(r) = &mut s.reading {
                        r.toggle_cover_page_offset(&mut s.prefs);
                    }
                })
                .child(
                    text(t(LocKey::CoverOffset))
                        .font(Theme::ui_font(11.0, 600.0))
                        .color(if cover {
                            Theme::ACCENT_SOFT
                        } else {
                            Theme::TEXT_SECONDARY
                        })
                        .a11y_hidden(),
                ),
        );
    }

    r
}

fn zoom_and_footer_row(session: &ReadingSession, is_full_screen: bool) -> El {
    let zoom_pct = (session.zoom * 100.0).round() as usize;

    row()
        .w_full()
        .pt(4.0)
        .items_center()
        .gap(6.0)
        .child(small_icon_btn(
            "sidebar-zoom-out",
            &icons::MINUS,
            t(LocKey::ZoomOutHelp),
            session.zoom > 1.01,
            |s, tx| {
                if let Some(r) = &mut s.reading {
                    r.zoom_out(tx);
                }
            },
        ))
        .child(
            el().key("sidebar-zoom-reset")
                .role("button")
                .label(t(LocKey::ResetZoomHelp))
                .help(t(LocKey::ResetZoomHelp))
                .focusable(true)
                .cursor(Cursor::Pointer)
                .px(8.0)
                .py(5.0)
                .radius(6.0)
                .fill(Theme::rgba(1.0, 1.0, 1.0, 0.05))
                .hover(Theme::rgba(1.0, 1.0, 1.0, 0.10))
                .on_press_tx(|s: &mut AppState, tx| {
                    if let Some(r) = &mut s.reading {
                        r.reset_zoom(true, tx);
                    }
                })
                .child(
                    text(format!("{zoom_pct}%"))
                        .font(Theme::mono_font(11.0, 600.0))
                        .color(Theme::TEXT_PRIMARY)
                        .a11y_hidden(),
                ),
        )
        .child(small_icon_btn(
            "sidebar-zoom-in",
            &icons::PLUS,
            t(LocKey::ZoomInHelp),
            session.zoom < 4.99,
            |s, tx| {
                if let Some(r) = &mut s.reading {
                    r.zoom_in(tx);
                }
            },
        ))
        .child(spacer())
        .child(small_icon_btn(
            "sidebar-help",
            &icons::QUESTION_CIRCLE,
            t(LocKey::ControlsHelp),
            true,
            |s, _tx| {
                if let Some(r) = &mut s.reading {
                    r.toggle_help();
                }
            },
        ))
        .child(small_icon_btn(
            "sidebar-fullscreen",
            if is_full_screen {
                &icons::SHRINK_DIAGONAL
            } else {
                &icons::EXPAND_DIAGONAL
            },
            t(LocKey::FullScreenHelp),
            true,
            move |_s, tx| tx.set_full_screen(!is_full_screen),
        ))
}

fn section_label(label: &str) -> El {
    text(label)
        .font(Theme::rounded_font(10.0, 700.0).tracking(1.1))
        .color(Theme::TEXT_TERTIARY)
}

fn small_icon_btn(
    key: &'static str,
    ic: &'static Icon,
    help: &str,
    enabled: bool,
    on_press: impl Fn(&mut AppState, &mut Tx) + 'static,
) -> El {
    let mut b = el()
        .key(key)
        .role("button")
        .label(help)
        .help(help)
        .size(26.0, 26.0)
        .radius(7.0)
        .center()
        .fill(Theme::rgba(1.0, 1.0, 1.0, 0.05))
        .border(1.0, Theme::STROKE)
        .opacity(if enabled { 1.0 } else { 0.35 })
        .disabled(!enabled)
        .child(icon(ic, 11.5).color(Theme::TEXT_SECONDARY).a11y_hidden());
    if enabled {
        b = b
            .focusable(true)
            .cursor(Cursor::Pointer)
            .press_scale(0.94)
            .press_motion(Theme::SNAPPY, Theme::SNAPPY)
            .hover(Theme::rgba(1.0, 1.0, 1.0, 0.11))
            .on_press_tx(on_press);
    }
    b
}
