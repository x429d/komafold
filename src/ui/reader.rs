use crate::core::image_pipeline::{ImagePrefetcher, PageImageState};
use crate::core::localization::{LocKey, t, tf1};
use crate::core::reader_logic::{
    PageLayoutCalculator, ReaderClickAction, ReaderInteraction, ReaderScrollAxis, ReaderSideZone,
    WebtoonStripLayout,
};
use crate::models::{FitMode, LayoutMode, PageRenderQuality, PageSlot, ReadingDirection};
use crate::state::AppState;
use crate::state::reading_session::ReadingSession;
use crate::ui::reader_overlays::{
    chapter_picker_overlay, reader_page_entry_overlay, reader_shortcuts_overlay,
};
use crate::ui::reader_sidebar::reader_sidebar;
use crate::ui::theme::{Theme, icons};
use rune::{
    Align, Anim, Color, Cursor, Cx, Drag, El, GesturePhase, MagnifyEvent, Phase, PointerButton,
    PointerEvent, PointerPress, ScrollPos, Spring, SpringPair, SurfaceFit, Transition, WheelEvent,
    col, el, icon, row, text,
};
use rune_kit::{Kit, Menu, MenuItem, ScrollBar};
use std::time::{Duration, Instant};

pub fn reader_view(
    s: &AppState,
    session: &ReadingSession,
    cx: &Cx<AppState>,
    kit: &Kit,
    overlays: &mut Vec<El>,
) -> El {
    let vp_w = session.viewport_size[0].max(320.0);
    let vp_h = session.viewport_size[1].max(240.0);

    let main_canvas = if session.is_loading_chapter {
        loading_chapter_view()
    } else if session.layout_mode == LayoutMode::Webtoon {
        webtoon_canvas(s, session, vp_w, vp_h, cx, kit, overlays)
    } else {
        page_canvas(s, session, vp_w, vp_h, cx, kit, overlays)
    };

    let mut root = el()
        .key("reader-root")
        .w_full()
        .h_full()
        .fill(Theme::READER_BACKGROUND)
        .on_pointer_move_local(|s: &mut AppState, ev: PointerEvent, tx| {
            let mut visibility_changed = false;
            let mut zone_changed = false;
            if let Some(r) = &mut s.reading {
                r.last_pointer_viewport = [ev.x, ev.y];
                visibility_changed = r.chrome.update_pointer(ev.x, tx);
                let next_zone = if r.chrome.is_side_visible
                    && ev.x <= crate::ui::reader_sidebar::SIDEBAR_WIDTH
                {
                    ReaderSideZone::Middle
                } else {
                    ReaderInteraction::side_zone(ev.x, r.viewport_size[0])
                };
                if next_zone != r.pointer_zone {
                    r.pointer_zone = next_zone;
                    zone_changed = true;
                }
            }
            if !visibility_changed && !zone_changed {
                tx.live_only();
            } else if !visibility_changed && zone_changed {
                tx.instant();
            }
        })
        .on_hover_change(|s: &mut AppState, hovered, tx| {
            let mut visibility_changed = false;
            if !hovered && let Some(r) = &mut s.reading {
                visibility_changed = r.chrome.pointer_exited(tx);
            }
            if !visibility_changed {
                tx.live_only();
            }
        })
        .on_button(|s: &mut AppState, btn: PointerButton, tx| {
            if s.reading.is_none() {
                return false;
            }
            match btn {
                PointerButton::Back => {
                    s.reader_step(false, tx);
                    true
                }
                PointerButton::Forward => {
                    s.reader_step(true, tx);
                    true
                }
                _ => false,
            }
        })
        .child(main_canvas)
        .child(
            // Transparent top titlebar drag zone matching Komafold's 36pt draggable chrome.
            el().key("reader-drag-strip")
                .pin(Some(0.0), Some(0.0), Some(0.0), None)
                .h(36.0)
                .window_drag(),
        );

    if !session.is_loading_chapter && !session.chrome.is_side_visible {
        root = root.child(corner_page_pill(session));
    }

    if !session.is_loading_chapter
        && is_at_end_of_chapter(session)
        && !session.is_help_visible
        && !session.is_chapter_picker_visible
    {
        if let Some(pill) = end_of_chapter_pill(s, session) {
            root = root.child(pill);
        }
    }

    if session.chrome.is_side_visible {
        root = root.child(
            el().key("reader-sidebar-pin")
                .pin(Some(0.0), Some(0.0), None, Some(0.0))
                .transition(
                    Transition::offset(-26.0, 0.0)
                        .combined(Transition::opacity())
                        .springs(SpringPair::new(
                            Spring::smooth(0.22, 0.0),
                            Spring::smooth(0.18, 0.0),
                        )),
                )
                .child(reader_sidebar(s, session, cx)),
        );
    }

    if let Some(toast) = &session.toast {
        root = root.child(toast_pill(toast));
    }

    if let Some(picker) = chapter_picker_overlay(s, session, kit) {
        overlays.push(picker);
    }
    if let Some(help) = reader_shortcuts_overlay(session) {
        overlays.push(help);
    }
    if let Some(entry) = reader_page_entry_overlay(session) {
        overlays.push(entry);
    }

    root
}

fn build_spread_el(
    session: &ReadingSession,
    spread_idx: usize,
    x_offset: f32,
    quality: PageRenderQuality,
    vp_w: f32,
    vp_h: f32,
) -> Option<El> {
    let spread = session.spreads.get(spread_idx)?;
    let mut slots: Vec<PageSlot> = spread
        .page_indices
        .iter()
        .filter_map(|&idx| session.page_slots.get(idx).cloned())
        .collect();
    if slots.is_empty() {
        return None;
    }
    if session.direction == ReadingDirection::Rtl {
        slots.reverse();
    }

    let layout = PageLayoutCalculator::layout(&slots, session.fit_mode, [vp_w, vp_h], 12.0);
    let mut spread_layer = el()
        .key(format!(
            "spread-{}-{}-{}",
            session.id, session.chapter.id, spread_idx
        ))
        .w(vp_w)
        .h(vp_h)
        .absolute(x_offset, 0.0)
        .frame_motion(Anim::INSTANT);

    let ox = (vp_w - layout.surface_rect[2]) * 0.5;
    let oy = (vp_h - layout.surface_rect[3]) * 0.5;
    for (slot, rect) in slots.iter().zip(layout.page_rects.iter()) {
        let [rx, ry, pw, ph] = *rect;
        let card = page_image_box(slot, quality, pw, ph)
            .key(format!("page-{}", slot.source.cache_key()))
            .absolute(ox + rx, oy + ry);
        spread_layer = spread_layer.child(card);
    }
    Some(spread_layer)
}

fn page_canvas(
    s: &AppState,
    session: &ReadingSession,
    vp_w: f32,
    vp_h: f32,
    cx: &Cx<AppState>,
    kit: &Kit,
    overlays: &mut Vec<El>,
) -> El {
    let quality = session.render_quality();
    let Some(current_spread) =
        build_spread_el(session, session.spread_index, 0.0, quality, vp_w, vp_h)
    else {
        return el().w_full().h_full().fill(Theme::READER_BACKGROUND);
    };

    let stride = vp_w + ReadingSession::TURN_PAGE_GAP;
    let mut turn_strip = el()
        .key("reader-turn-strip")
        .w(vp_w)
        .h(vp_h)
        .live_offset(&session.turn_offset)
        .child(current_spread);

    if let Some((exit_idx, exit_sign)) = session.exiting_spread
        && exit_idx != session.spread_index
        && let Some(exit_el) =
            build_spread_el(session, exit_idx, exit_sign * stride, quality, vp_w, vp_h)
    {
        turn_strip = turn_strip.child(exit_el);
    } else if let Some(peek_forward) = session.peek_direction {
        let peek_idx = if peek_forward && session.spread_index + 1 < session.spreads.len() {
            Some(session.spread_index + 1)
        } else if !peek_forward && session.spread_index > 0 {
            Some(session.spread_index - 1)
        } else {
            None
        };
        if let Some(idx) = peek_idx {
            let from_right = ReaderInteraction::comes_from_right(peek_forward, session.direction);
            let x_sign = if from_right { 1.0 } else { -1.0 };
            if let Some(peek_el) =
                build_spread_el(session, idx, x_sign * stride, quality, vp_w, vp_h)
            {
                turn_strip = turn_strip.child(peek_el);
            }
        }
    }

    let stage = el()
        .key("reader-page-stage")
        .w_full()
        .h_full()
        .origin(0.5, 0.5)
        .live_scale(&session.live_zoom)
        .live_offset(&session.live_pan)
        .child(turn_strip);

    let can_pan = session.can_pan();
    let cursor = if can_pan {
        if session.is_dragging_pan {
            Cursor::Grabbing
        } else {
            Cursor::Grab
        }
    } else if session.pointer_zone == ReaderSideZone::Middle {
        Cursor::Default
    } else {
        Cursor::Pointer
    };
    let trigger = el()
        .key("reader-page-canvas")
        .w_full()
        .h_full()
        .clip_rounded(0.0)
        .cursor(cursor)
        .on_drag(move |s: &mut AppState, d: &mut Drag, tx| {
            let click_action = {
                let Some(r) = &mut s.reading else {
                    return;
                };
                if r.can_pan() {
                    match d.phase {
                        Phase::Down => {
                            r.drag_pan_start = r.pan;
                            r.is_dragging_pan = false;
                            tx.live_only();
                            None
                        }
                        Phase::Move => {
                            if d.dx.hypot(d.dy) > 3.0 {
                                r.is_dragging_pan = true;
                                let next = [r.drag_pan_start[0] + d.dx, r.drag_pan_start[1] + d.dy];
                                r.set_camera(r.zoom, next);
                            }
                            tx.live_only();
                            None
                        }
                        Phase::Up => {
                            r.is_dragging_pan = false;
                            if d.dx.hypot(d.dy) <= 6.0 && d.clicks == 1 {
                                let w = r.viewport_size[0].max(1.0);
                                Some(ReaderInteraction::click_action(d.x, w, r.direction))
                            } else {
                                tx.live_only();
                                None
                            }
                        }
                    }
                } else if d.phase == Phase::Up && d.dx.hypot(d.dy) <= 6.0 && d.clicks == 1 {
                    let w = r.viewport_size[0].max(1.0);
                    Some(ReaderInteraction::click_action(d.x, w, r.direction))
                } else {
                    tx.live_only();
                    None
                }
            };
            if let Some(action) = click_action {
                match action {
                    ReaderClickAction::Next => s.reader_step(true, tx),
                    ReaderClickAction::Previous => s.reader_step(false, tx),
                    ReaderClickAction::None => {}
                }
            }
        })
        .on_double_press_tx(|s: &mut AppState, tx| {
            if let Some(r) = &mut s.reading {
                let anchor = r.last_pointer_viewport;
                if r.zoom > 1.05
                    || ReaderInteraction::side_zone(anchor[0], r.viewport_size[0])
                        == ReaderSideZone::Middle
                {
                    r.smart_zoom_at(anchor, tx);
                }
            }
        })
        .on_wheel(handle_page_wheel)
        .on_magnify(|s: &mut AppState, ev: MagnifyEvent, tx| {
            let Some(r) = &mut s.reading else {
                return false;
            };
            let target = r.zoom * (1.0 + ev.delta).max(0.2);
            r.zoom_at(target, [ev.x, ev.y], false, tx);
            true
        })
        .on_smart_magnify(|s: &mut AppState, x, y, tx| {
            let Some(r) = &mut s.reading else {
                return false;
            };
            r.smart_zoom_at([x, y], tx);
            true
        })
        .on_secondary_press(|s: &mut AppState, press: PointerPress, _tx| {
            s.close_menus();
            s.reader_context_menu = Some([press.x, press.y]);
        })
        .child(stage);

    wrap_reader_context_menu(s, session, cx, kit, overlays, trigger)
}

fn handle_page_wheel(s: &mut AppState, ev: WheelEvent, tx: &mut rune::Tx) -> bool {
    const SWIPE_THRESHOLD: f32 = 42.0;

    let can_prev_step = s.can_step_in_reader(false);
    let can_next_step = s.can_step_in_reader(true);
    let mut rebound_if_boundary = false;

    let step_dir = {
        let Some(r) = &mut s.reading else {
            return false;
        };
        if ev.mods.cmd || (!cfg!(target_os = "macos") && ev.mods.ctrl) {
            let prev_quality = r.render_quality();
            let scale = if ev.precise { 0.008 } else { 0.004 };
            let factor = (ev.dy * scale).exp().clamp(0.75, 1.35);
            let target = r.zoom * factor;
            r.zoom_at(target, [ev.x, ev.y], false, tx);
            if !r.chrome.is_side_visible && r.render_quality() == prev_quality {
                tx.live_only();
            }
            return true;
        }

        let raw_axis = ReaderInteraction::scroll_axis(ev.dx, ev.dy);
        let now = Instant::now();

        if ev.momentum {
            if ev.phase == GesturePhase::Ended {
                r.wheel_momentum_accum = 0.0;
                tx.live_only();
                return true;
            }
            let eff_axis = r.wheel_gesture_axis.unwrap_or(raw_axis);
            let allow_horiz_swipe =
                eff_axis == ReaderScrollAxis::Horizontal && r.zoom <= 1.01 && r.fits_horizontally();
            if r.can_pan() && !allow_horiz_swipe && !r.wheel_fired {
                let next = [r.pan[0] + ev.dx, r.pan[1] + ev.dy];
                r.set_camera(r.zoom, next);
                tx.live_only();
                return true;
            }
            if !r.wheel_fired
                && r.wheel_momentum_accum != 0.0
                && r.zoom <= 1.01
                && r.fits_horizontally()
                && ev.dx.abs() >= ev.dy.abs()
                && ev.dx.abs() > 0.01
                && ev.dx.signum() == r.wheel_momentum_accum.signum()
            {
                r.wheel_momentum_accum += ev.dx;
                if r.wheel_momentum_accum.abs() >= SWIPE_THRESHOLD {
                    let is_next = ReaderInteraction::wheel_step_is_next(
                        r.wheel_momentum_accum,
                        ReaderScrollAxis::Horizontal,
                        r.direction,
                    );
                    r.wheel_momentum_accum = 0.0;
                    r.wheel_fired = true;
                    r.last_wheel_step = Some(now);
                    rebound_if_boundary = true;
                    Some(is_next)
                } else {
                    tx.live_only();
                    return true;
                }
            } else {
                tx.live_only();
                return true;
            }
        } else {
            let mut ended_commit: Option<bool> = None;
            if ev.precise {
                match ev.phase {
                    GesturePhase::Began => {
                        let caught_x = r.begin_swipe_gesture();
                        r.wheel_in_phased_gesture = true;
                        r.wheel_accum = caught_x;
                        r.wheel_gesture_dx = caught_x;
                        r.wheel_gesture_dy = 0.0;
                        r.wheel_last_dy = 0.0;
                        r.wheel_momentum_accum = 0.0;
                        r.wheel_fired = false;
                        r.wheel_gesture_axis =
                            (caught_x.abs() >= 6.0).then_some(ReaderScrollAxis::Horizontal);
                        r.wheel_last_event = Some(now);
                        if ev.dx.abs() < 0.01 && ev.dy.abs() < 0.01 {
                            tx.live_only();
                            return true;
                        }
                    }
                    GesturePhase::Ended => {
                        let was_phased_horiz = r.wheel_in_phased_gesture
                            && r.wheel_gesture_axis == Some(ReaderScrollAxis::Horizontal)
                            && !r.wheel_fired
                            && r.zoom <= 1.01
                            && r.fits_horizontally();
                        let was_phased_vert = r.wheel_in_phased_gesture
                            && r.wheel_gesture_axis == Some(ReaderScrollAxis::Vertical)
                            && !r.wheel_fired
                            && !r.can_pan();
                        let pending_accum = r.wheel_accum;
                        let pending_dy = r.wheel_gesture_dy;
                        let last_dy = r.wheel_last_dy;
                        let dir = r.direction;
                        r.wheel_in_phased_gesture = false;
                        r.wheel_accum = 0.0;
                        r.wheel_gesture_dx = 0.0;
                        r.wheel_gesture_dy = 0.0;
                        r.wheel_last_dy = 0.0;
                        r.wheel_gesture_axis = None;
                        r.wheel_last_event = Some(now);

                        if was_phased_horiz {
                            if pending_accum.abs() >= SWIPE_THRESHOLD {
                                r.wheel_fired = true;
                                r.wheel_momentum_accum = 0.0;
                                r.last_wheel_step = Some(now);
                                rebound_if_boundary = true;
                                ended_commit = Some(ReaderInteraction::wheel_step_is_next(
                                    pending_accum,
                                    ReaderScrollAxis::Horizontal,
                                    dir,
                                ));
                            } else {
                                r.wheel_fired = false;
                                r.wheel_momentum_accum = pending_accum;
                                r.rebound_swipe(tx);
                                tx.live_only();
                                return true;
                            }
                        } else if was_phased_vert {
                            r.wheel_fired = false;
                            r.wheel_momentum_accum = 0.0;
                            if pending_dy.abs() >= SWIPE_THRESHOLD
                                || (pending_dy.abs() >= 20.0
                                    && last_dy.abs() >= 6.0
                                    && last_dy.signum() == pending_dy.signum())
                            {
                                r.wheel_fired = true;
                                r.last_wheel_step = Some(now);
                                ended_commit = Some(ReaderInteraction::wheel_step_is_next(
                                    pending_dy,
                                    ReaderScrollAxis::Vertical,
                                    dir,
                                ));
                            } else {
                                tx.live_only();
                                return true;
                            }
                        } else {
                            r.wheel_fired = false;
                            r.wheel_momentum_accum = 0.0;
                            r.rebound_swipe(tx);
                            tx.live_only();
                            return true;
                        }
                    }
                    GesturePhase::Moved => {
                        r.wheel_momentum_accum = 0.0;
                        if !r.wheel_in_phased_gesture
                            && r.wheel_last_event.is_some_and(|t| {
                                now.duration_since(t) >= Duration::from_millis(180)
                            })
                        {
                            r.wheel_accum = 0.0;
                            r.wheel_gesture_dx = 0.0;
                            r.wheel_gesture_dy = 0.0;
                            r.wheel_last_dy = 0.0;
                            r.wheel_fired = false;
                            r.wheel_gesture_axis = None;
                            r.reset_turn_animation();
                        }
                        r.wheel_last_event = Some(now);
                    }
                }
            }

            if let Some(is_next) = ended_commit {
                Some(is_next)
            } else {
                if r.wheel_in_phased_gesture {
                    r.wheel_gesture_dx += ev.dx;
                    r.wheel_gesture_dy += ev.dy;
                    if ev.dy.abs() > 0.01 {
                        r.wheel_last_dy = ev.dy;
                    }
                    if r.wheel_gesture_axis.is_none() {
                        if r.wheel_gesture_dx.abs() + r.wheel_gesture_dy.abs() >= 6.0 {
                            r.wheel_gesture_axis = Some(ReaderInteraction::scroll_axis(
                                r.wheel_gesture_dx,
                                r.wheel_gesture_dy,
                            ));
                            if r.wheel_gesture_axis == Some(ReaderScrollAxis::Horizontal) {
                                r.wheel_accum = r.wheel_gesture_dx - ev.dx;
                            } else {
                                r.wheel_accum = r.wheel_gesture_dy - ev.dy;
                            }
                        } else {
                            tx.live_only();
                            return true;
                        }
                    }
                }

                let eff_axis = r.wheel_gesture_axis.unwrap_or(raw_axis);
                let allow_horiz_swipe = eff_axis == ReaderScrollAxis::Horizontal
                    && r.zoom <= 1.01
                    && r.fits_horizontally();

                if r.wheel_fired {
                    tx.live_only();
                    return true;
                }

                if r.can_pan() && !allow_horiz_swipe {
                    let next = [r.pan[0] + ev.dx, r.pan[1] + ev.dy];
                    r.set_camera(r.zoom, next);
                    tx.live_only();
                    return true;
                }

                let primary = if eff_axis == ReaderScrollAxis::Horizontal {
                    ev.dx
                } else {
                    ev.dy
                };

                if !ev.precise {
                    if primary.abs() < 0.01 {
                        return false;
                    }
                    if r.last_wheel_step
                        .is_some_and(|t| now.duration_since(t) < Duration::from_millis(110))
                    {
                        tx.live_only();
                        return true;
                    }
                    r.last_wheel_step = Some(now);
                    Some(ReaderInteraction::wheel_step_is_next(
                        primary,
                        eff_axis,
                        r.direction,
                    ))
                } else if allow_horiz_swipe && r.wheel_in_phased_gesture {
                    r.wheel_accum += primary;
                    let is_next = ReaderInteraction::wheel_step_is_next(
                        r.wheel_accum,
                        ReaderScrollAxis::Horizontal,
                        r.direction,
                    );
                    let can_turn = if is_next {
                        can_next_step
                    } else {
                        can_prev_step
                    };
                    let has_in_chapter_peek = if is_next {
                        r.spread_index + 1 < r.spreads.len()
                    } else {
                        r.spread_index > 0
                    };
                    let max_follow = (r.viewport_size[0] * 0.85).max(240.0);
                    let visual_x = if has_in_chapter_peek {
                        r.wheel_accum.clamp(-max_follow, max_follow)
                    } else if can_turn {
                        (r.wheel_accum * 0.45).clamp(-110.0, 110.0)
                    } else {
                        (r.wheel_accum * 0.22).clamp(-48.0, 48.0)
                    };
                    r.turn_offset.snap([visual_x, 0.0]);
                    let wanted_peek =
                        (has_in_chapter_peek && r.wheel_accum.abs() >= 2.0).then_some(is_next);
                    if wanted_peek != r.peek_direction {
                        r.peek_direction = wanted_peek;
                        tx.instant();
                    } else {
                        tx.live_only();
                    }
                    None
                } else {
                    r.wheel_accum += primary;
                    if r.wheel_accum.abs() >= SWIPE_THRESHOLD {
                        let is_next = ReaderInteraction::wheel_step_is_next(
                            r.wheel_accum,
                            eff_axis,
                            r.direction,
                        );
                        r.wheel_accum = 0.0;
                        r.wheel_fired = true;
                        r.last_wheel_step = Some(now);
                        Some(is_next)
                    } else {
                        tx.live_only();
                        None
                    }
                }
            }
        }
    };
    if let Some(is_next) = step_dir {
        let can_turn = if is_next {
            can_next_step
        } else {
            can_prev_step
        };
        if rebound_if_boundary && !can_turn {
            if let Some(r) = &mut s.reading {
                r.rebound_swipe(tx);
            }
        }
        s.reader_step(is_next, tx);
    }
    true
}

fn webtoon_canvas(
    s: &AppState,
    session: &ReadingSession,
    vp_w: f32,
    vp_h: f32,
    cx: &Cx<AppState>,
    kit: &Kit,
    overlays: &mut Vec<El>,
) -> El {
    let strip = WebtoonStripLayout::make(
        &session.page_slots,
        session.fit_mode,
        [vp_w, vp_h],
        session.zoom,
    );
    let quality = session.render_quality();
    let current = session.current_page_index;
    let content_w = strip.strip_width.max(vp_w);

    let mut strip_col = col().key("webtoon-strip").w(content_w).items_center();

    for (i, slot) in session.page_slots.iter().enumerate() {
        let pw = strip.widths.get(i).copied().unwrap_or(vp_w).max(1.0);
        let h = strip.heights.get(i).copied().unwrap_or(600.0).max(1.0);
        let in_window = (i as isize - current as isize).abs() <= 8;

        let inner = if in_window {
            page_image_box(slot, quality, pw, h)
        } else {
            el().w(pw).h(h).fill(Theme::BACKGROUND_DEEP)
        };

        let page_el = el()
            .key(format!("webtoon-page-{i}"))
            .w(pw)
            .h(h)
            .child(inner);
        strip_col = strip_col.child(page_el);
    }

    let can_pan = session.can_pan();
    let scroll_live = session.webtoon_scroll.clone();
    let waker = s.waker.clone();

    let viewport = col()
        .key("webtoon-scroll")
        .w_full()
        .h_full()
        .scroll_xy()
        .cursor(if can_pan {
            if session.is_dragging_pan {
                Cursor::Grabbing
            } else {
                Cursor::Grab
            }
        } else if session.pointer_zone == ReaderSideZone::Middle {
            Cursor::Default
        } else {
            Cursor::Pointer
        })
        .on_scroll_offset(move |pos: ScrollPos| {
            let prev_y = scroll_live.get()[1];
            scroll_live.set(pos.offset);
            if (pos.offset[1] - prev_y).abs() > 1.0
                && let Some(w) = &waker
            {
                w();
            }
        })
        .on_drag(move |s: &mut AppState, d: &mut Drag, tx| {
            let click_action = {
                let Some(r) = &mut s.reading else {
                    return;
                };
                if r.can_pan() {
                    let layout = WebtoonStripLayout::make(
                        &r.page_slots,
                        r.fit_mode,
                        r.viewport_size,
                        r.zoom,
                    );
                    let vw = r.viewport_size[0].max(1.0);
                    let vh = r.viewport_size[1].max(1.0);
                    let max_x = (layout.strip_width.max(vw) - vw).max(0.0);
                    let max_y = (layout.total_height - vh).max(0.0);
                    match d.phase {
                        Phase::Down => {
                            r.drag_pan_start = r.webtoon_scroll.get();
                            r.is_dragging_pan = false;
                            tx.live_only();
                        }
                        Phase::Move => {
                            if d.dx.hypot(d.dy) > 3.0 {
                                r.is_dragging_pan = true;
                            }
                            let next_x = (r.drag_pan_start[0] - d.dx).clamp(0.0, max_x);
                            let next_y = (r.drag_pan_start[1] - d.dy).clamp(0.0, max_y);
                            r.webtoon_scroll.set([next_x, next_y]);
                            tx.scroll_to_instant("webtoon-scroll", next_x, next_y);
                            tx.live_only();
                        }
                        Phase::Up => {
                            r.is_dragging_pan = false;
                            tx.live_only();
                        }
                    }
                    None
                } else if d.phase == Phase::Up && d.dx.hypot(d.dy) <= 6.0 && d.clicks == 1 {
                    let w = r.viewport_size[0].max(1.0);
                    Some(ReaderInteraction::click_action(d.x, w, r.direction))
                } else {
                    tx.live_only();
                    None
                }
            };
            if let Some(action) = click_action {
                match action {
                    ReaderClickAction::Next => s.reader_step(true, tx),
                    ReaderClickAction::Previous => s.reader_step(false, tx),
                    ReaderClickAction::None => {}
                }
            }
        })
        .on_double_press_tx(|s: &mut AppState, tx| {
            if let Some(r) = &mut s.reading {
                let anchor = r.last_pointer_viewport;
                if r.zoom > 1.05
                    || ReaderInteraction::side_zone(anchor[0], r.viewport_size[0])
                        == ReaderSideZone::Middle
                {
                    r.smart_zoom_at(anchor, tx);
                }
            }
        })
        .on_wheel(|s: &mut AppState, ev: WheelEvent, tx| {
            let Some(r) = &mut s.reading else {
                return false;
            };
            if ev.mods.cmd || (!cfg!(target_os = "macos") && ev.mods.ctrl) {
                let scale = if ev.precise { 0.008 } else { 0.004 };
                let factor = (ev.dy * scale).exp().clamp(0.75, 1.35);
                let target = r.zoom * factor;
                r.zoom_at(target, [ev.x, ev.y], false, tx);
                return true;
            }
            false
        })
        .on_magnify(|s: &mut AppState, ev: MagnifyEvent, tx| {
            let Some(r) = &mut s.reading else {
                return false;
            };
            let target = r.zoom * (1.0 + ev.delta).max(0.2);
            r.zoom_at(target, [ev.x, ev.y], false, tx);
            true
        })
        .on_smart_magnify(|s: &mut AppState, x, y, tx| {
            let Some(r) = &mut s.reading else {
                return false;
            };
            r.smart_zoom_at([x, y], tx);
            true
        })
        .on_secondary_press(|s: &mut AppState, press: PointerPress, _tx| {
            s.close_menus();
            s.reader_context_menu = Some([press.x, press.y]);
        })
        .child(strip_col);

    let scrolled = viewport.scroll_bars_xy(kit).w_full().h_full();
    wrap_reader_context_menu(s, session, cx, kit, overlays, scrolled)
}

fn page_image_box(slot: &PageSlot, quality: PageRenderQuality, w: f32, h: f32) -> El {
    let prefetcher = ImagePrefetcher::shared();
    let (pixels, state) = prefetcher.request_visible(&slot.source, quality);
    let display_pixels = match &state {
        PageImageState::Ready(_) => pixels,
        PageImageState::Loading if quality == PageRenderQuality::High => prefetcher
            .cached_ready_pixels(&slot.source, PageRenderQuality::Standard)
            .unwrap_or(pixels),
        _ => pixels,
    };

    let mut box_el = el().w(w).h(h).fill(Theme::BACKGROUND_DEEP);
    match state {
        PageImageState::Failed(_) => {
            box_el = box_el.center().child(
                col()
                    .items_center()
                    .gap(8.0)
                    .child(icon(&icons::TRIANGLE_WARN, 24.0).color(Theme::ACCENT_SOFT))
                    .child(
                        text(tf1(LocKey::OpenPageFailed, slot.source.display_name()))
                            .font(Theme::ui_font(12.0, 500.0))
                            .color(Theme::TEXT_SECONDARY),
                    ),
            );
        }
        _ => {
            box_el = box_el.pixels_fit(&display_pixels, SurfaceFit::Fit);
        }
    }
    box_el
}

fn wrap_reader_context_menu(
    s: &AppState,
    session: &ReadingSession,
    cx: &Cx<AppState>,
    kit: &Kit,
    overlays: &mut Vec<El>,
    trigger: El,
) -> El {
    let Some(pt) = s.reader_context_menu else {
        return trigger;
    };
    let is_full_screen = cx.is_full_screen();
    let mut menu = Menu::new("reader-ctx-menu")
        .standard()
        .open(true)
        .at(pt[0], pt[1])
        .on_close(|s: &mut AppState| s.reader_context_menu = None)
        .item(
            MenuItem::new(t(LocKey::PreviousPage))
                .icon(&icons::CHEVRON_LEFT)
                .on_select_tx(|s: &mut AppState, tx| {
                    s.reader_context_menu = None;
                    s.reader_step(false, tx);
                }),
        )
        .item(
            MenuItem::new(t(LocKey::NextPage))
                .icon(&icons::CHEVRON_RIGHT)
                .on_select_tx(|s: &mut AppState, tx| {
                    s.reader_context_menu = None;
                    s.reader_step(true, tx);
                }),
        )
        .item(
            MenuItem::new(t(LocKey::GoToPage))
                .shortcut("G")
                .on_select_tx(|s: &mut AppState, tx| {
                    s.reader_context_menu = None;
                    if let Some(r) = &mut s.reading {
                        r.begin_page_entry(tx);
                    }
                }),
        )
        .item(
            MenuItem::new(t(LocKey::ChapterPickerTitle))
                .icon(&icons::LIST_BULLET)
                .shortcut("L")
                .on_select_tx(|s: &mut AppState, tx| {
                    s.reader_context_menu = None;
                    if let Some(r) = &mut s.reading {
                        r.toggle_chapter_picker(tx);
                    }
                }),
        )
        .separator();

    for mode in LayoutMode::ALL {
        let key = match mode {
            LayoutMode::Single => LocKey::LayoutSingle,
            LayoutMode::Spread => LocKey::LayoutSpread,
            LayoutMode::Webtoon => LocKey::LayoutWebtoon,
        };
        menu = menu.item(
            MenuItem::new(t(key))
                .checked(session.layout_mode == mode)
                .shortcut(mode.shortcut_key())
                .on_select_tx(move |s: &mut AppState, tx| {
                    s.reader_context_menu = None;
                    if let Some(r) = &mut s.reading {
                        r.set_layout_mode(mode, &mut s.prefs, tx);
                    }
                }),
        );
    }

    menu = menu.separator();
    for fit in FitMode::ALL {
        let key = match fit {
            FitMode::FitHeight => LocKey::FitHeight,
            FitMode::FitWidth => LocKey::FitWidth,
            FitMode::Original => LocKey::FitOriginal,
        };
        menu = menu.item(
            MenuItem::new(t(key))
                .checked(session.fit_mode == fit)
                .shortcut(fit.shortcut_key())
                .on_select_tx(move |s: &mut AppState, tx| {
                    s.reader_context_menu = None;
                    if let Some(r) = &mut s.reading {
                        r.set_fit_mode(fit, &mut s.prefs, tx);
                    }
                }),
        );
    }

    menu = menu
        .separator()
        .item(
            MenuItem::new(t(if session.direction == ReadingDirection::Rtl {
                LocKey::DirectionRtl
            } else {
                LocKey::DirectionLtr
            }))
            .shortcut("T")
            .on_select(|s: &mut AppState| {
                s.reader_context_menu = None;
                if let Some(r) = &mut s.reading {
                    r.toggle_direction(&mut s.prefs);
                }
            }),
        )
        .item(
            MenuItem::new(t(LocKey::CoverOffset))
                .checked(session.cover_page_offset)
                .shortcut("C")
                .on_select(|s: &mut AppState| {
                    s.reader_context_menu = None;
                    if let Some(r) = &mut s.reading {
                        r.toggle_cover_page_offset(&mut s.prefs);
                    }
                }),
        )
        .separator()
        .item(
            MenuItem::new(t(LocKey::ResetZoom))
                .shortcut("0")
                .on_select_tx(|s: &mut AppState, tx| {
                    s.reader_context_menu = None;
                    if let Some(r) = &mut s.reading {
                        r.reset_zoom(true, tx);
                    }
                }),
        )
        .item(
            MenuItem::new(t(LocKey::FullScreen))
                .checked(is_full_screen)
                .shortcut("F")
                .on_select_tx(move |s: &mut AppState, tx| {
                    s.reader_context_menu = None;
                    tx.set_full_screen(!is_full_screen);
                }),
        )
        .item(
            MenuItem::new(t(LocKey::OpenControls))
                .shortcut("?")
                .on_select(|s: &mut AppState| {
                    s.reader_context_menu = None;
                    if let Some(r) = &mut s.reading {
                        r.show_help();
                    }
                }),
        )
        .separator()
        .item(
            MenuItem::new(t(LocKey::BackToLibrary))
                .shortcut("Esc")
                .on_select_tx(|s: &mut AppState, tx| {
                    s.reader_context_menu = None;
                    s.close_reader_tx(tx);
                }),
        )
        .trigger(trigger);

    menu.build(kit, overlays)
}

fn loading_chapter_view() -> El {
    el().key("reader-loading")
        .w_full()
        .h_full()
        .center()
        .transition(Transition::opacity().springs(SpringPair::new(
            Spring::smooth(0.16, 0.0),
            Spring::smooth(0.14, 0.0),
        )))
        .child(
            col()
                .items_center()
                .gap(12.0)
                .px(24.0)
                .py(18.0)
                .radius(14.0)
                .backdrop_blur(18.0)
                .fill(Theme::PANEL_STRONG.alpha(0.88))
                .border(1.0, Theme::STROKE)
                .child(icon(&icons::BOOK_CLOSED, 26.0).color(Theme::ACCENT_SOFT))
                .child(
                    text(t(LocKey::LoadingChapter))
                        .font(Theme::ui_font(12.5, 500.0))
                        .color(Theme::TEXT_SECONDARY),
                ),
        )
}

fn corner_page_pill(session: &ReadingSession) -> El {
    let pages = session.current_page_label();
    let label = match session.chapter_suffix() {
        Some(ch) => format!("{ch}  ·  {pages}"),
        None => pages,
    };

    el().key("corner-page-pill")
        .pin(None, None, Some(16.0), Some(14.0))
        .px(10.0)
        .py(5.0)
        .radius(999.0)
        .fill(Theme::PANEL.alpha(0.88))
        .border(1.0, Theme::STROKE)
        .transition(Transition::opacity().springs(SpringPair::new(
            Spring::smooth(0.18, 0.0),
            Spring::smooth(0.14, 0.0),
        )))
        .child(
            text(label)
                .font(Theme::mono_font(11.0, 600.0))
                .color(Theme::TEXT_SECONDARY),
        )
}

fn is_at_end_of_chapter(session: &ReadingSession) -> bool {
    let total = session.total_pages();
    if total == 0 {
        return false;
    }
    if session.layout_mode == LayoutMode::Webtoon {
        session.current_page_index + 1 >= total
    } else {
        session.spread_index + 1 >= session.spreads.len()
    }
}

fn end_of_chapter_pill(s: &AppState, session: &ReadingSession) -> Option<El> {
    let (next_manga, next_ch) = s.next_reading_target(&session.manga.id, &session.chapter.id)?;
    let subtitle = if next_manga.id == session.manga.id {
        next_ch.title
    } else if next_manga.chapters.len() <= 1
        || next_ch.title.eq_ignore_ascii_case(&next_manga.title)
    {
        next_manga.title
    } else {
        format!("{} · {}", next_manga.title, next_ch.title)
    };
    let label = tf1(LocKey::ToastNextUp, subtitle);

    Some(
        el().key("end-of-chapter-pill")
            .pin(None, None, Some(16.0), Some(48.0))
            .role("button")
            .label(label.clone())
            .focusable(true)
            .cursor(Cursor::Pointer)
            .px(14.0)
            .py(8.0)
            .radius(999.0)
            .backdrop_blur(18.0)
            .press_scale(0.97)
            .press_motion(Theme::SNAPPY, Theme::SNAPPY)
            .transition(
                Transition::offset(0.0, 16.0)
                    .combined(Transition::opacity())
                    .springs(SpringPair::new(Theme::SPRING, Spring::smooth(0.20, 0.0))),
            )
            .fill(Theme::ACCENT.alpha(0.92))
            .hover(Theme::ACCENT_SOFT)
            .border(1.0, Theme::rgba(1.0, 1.0, 1.0, 0.22))
            .shadow(8.0, 20.0, Theme::rgba(0.0, 0.0, 0.0, 0.55))
            .on_press_tx(|s: &mut AppState, tx| s.reader_next_chapter(tx))
            .child(
                row()
                    .gap(8.0)
                    .items_center()
                    .a11y_hidden()
                    .child(
                        text(label)
                            .font(Theme::ui_font(12.0, 600.0))
                            .color(Color::WHITE),
                    )
                    .child(icon(&icons::ARROW_RIGHT, 12.0).color(Color::WHITE)),
            ),
    )
}

fn toast_pill(msg: &str) -> El {
    row()
        .key("reader-toast")
        .w_full()
        .pin(Some(0.0), Some(22.0), Some(0.0), None)
        .center()
        .transition(
            Transition::offset(0.0, -16.0)
                .combined(Transition::opacity())
                .springs(SpringPair::new(Theme::SPRING, Spring::smooth(0.20, 0.0))),
        )
        .child(
            el().px(14.0)
                .py(8.0)
                .radius(999.0)
                .backdrop_blur(18.0)
                .fill(Theme::PANEL_STRONG.alpha(0.92))
                .border(1.0, Theme::STROKE_STRONG)
                .shadow(10.0, 24.0, Theme::rgba(0.0, 0.0, 0.0, 0.65))
                .child(
                    text(msg.to_owned())
                        .font(Theme::ui_font(12.5, 600.0))
                        .color(Theme::TEXT_PRIMARY)
                        .align(Align::Center),
                ),
        )
}
