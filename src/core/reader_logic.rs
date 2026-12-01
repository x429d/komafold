use crate::models::{
    ComputedPageLayout, FitMode, LayoutMode, PageSlot, ReaderSpread, ReadingDirection,
};
use rune::{Key, KeyEvent, Mods, PhysicalKeyCode};

pub struct SpreadBuilder;

impl SpreadBuilder {
    pub fn spreads(
        pages: &[PageSlot],
        mode: LayoutMode,
        first_page_as_cover: bool,
    ) -> Vec<ReaderSpread> {
        if pages.is_empty() {
            return Vec::new();
        }

        if mode != LayoutMode::Spread {
            return (0..pages.len())
                .map(|i| ReaderSpread {
                    id: i,
                    page_indices: vec![i],
                })
                .collect();
        }

        let mut result = Vec::new();
        let mut index = 0usize;
        if first_page_as_cover {
            result.push(ReaderSpread {
                id: 0,
                page_indices: vec![0],
            });
            index = 1;
        }

        while index < pages.len() {
            if pages[index].is_wide() {
                result.push(ReaderSpread {
                    id: index,
                    page_indices: vec![index],
                });
                index += 1;
            } else if index + 1 < pages.len() && !pages[index + 1].is_wide() {
                result.push(ReaderSpread {
                    id: index,
                    page_indices: vec![index, index + 1],
                });
                index += 2;
            } else {
                result.push(ReaderSpread {
                    id: index,
                    page_indices: vec![index],
                });
                index += 1;
            }
        }
        result
    }
}

pub struct PageLayoutCalculator;

impl PageLayoutCalculator {
    pub fn layout(
        slots: &[PageSlot],
        fit: FitMode,
        viewport: [f32; 2],
        gap: f32,
    ) -> ComputedPageLayout {
        let vw = viewport[0].floor().max(1.0);
        let vh = viewport[1].floor().max(1.0);

        if slots.is_empty() {
            return ComputedPageLayout {
                container_size: [vw, vh],
                surface_rect: [0.0, 0.0, vw, vh],
                page_rects: Vec::new(),
                scale: 1.0,
            };
        }

        let widths: Vec<f32> = slots.iter().map(|s| s.pixel_size[0].max(1.0)).collect();
        let heights: Vec<f32> = slots.iter().map(|s| s.pixel_size[1].max(1.0)).collect();
        let total_width: f32 =
            widths.iter().sum::<f32>() + gap * (slots.len().saturating_sub(1) as f32);
        let max_height = heights.iter().copied().fold(1.0f32, f32::max);

        let scale = match fit {
            FitMode::FitHeight => (vh / max_height).min(vw / total_width),
            FitMode::FitWidth => vw / total_width,
            FitMode::Original => 1.0,
        };
        let safe_scale = if scale.is_finite() && scale > 0.0 {
            scale
        } else {
            1.0
        };

        let surface_width = (total_width * safe_scale).max(1.0);
        let surface_height = (max_height * safe_scale).max(1.0);

        let container_width = vw.max(surface_width);
        let container_height = vh.max(surface_height);
        let origin_x = (container_width - surface_width) / 2.0;
        let origin_y = (container_height - surface_height) / 2.0;

        let mut page_rects = Vec::with_capacity(slots.len());
        let mut x = 0.0f32;
        for (index, width) in widths.iter().enumerate() {
            let scaled_width = width * safe_scale;
            let scaled_height = heights[index] * safe_scale;
            page_rects.push([
                x,
                (surface_height - scaled_height) / 2.0,
                scaled_width,
                scaled_height,
            ]);
            x += scaled_width + gap * safe_scale;
        }

        ComputedPageLayout {
            container_size: [container_width, container_height],
            surface_rect: [origin_x, origin_y, surface_width, surface_height],
            page_rects,
            scale: safe_scale,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct WebtoonStripLayout {
    pub strip_width: f32,
    pub widths: Vec<f32>,
    pub heights: Vec<f32>,
    pub tops: Vec<f32>,
    pub total_height: f32,
}

#[allow(dead_code)]
impl WebtoonStripLayout {
    pub fn empty() -> Self {
        Self {
            strip_width: 0.0,
            widths: Vec::new(),
            heights: Vec::new(),
            tops: Vec::new(),
            total_height: 0.0,
        }
    }

    pub fn make(pages: &[PageSlot], fit: FitMode, viewport: [f32; 2], zoom: f32) -> Self {
        let vw = viewport[0].floor().max(1.0);
        let vh = viewport[1].floor().max(1.0);
        let safe_zoom = if zoom.is_finite() {
            zoom.clamp(1.0, 5.0)
        } else {
            1.0
        };

        let mut widths = Vec::with_capacity(pages.len());
        let mut heights = Vec::with_capacity(pages.len());
        let mut tops = Vec::with_capacity(pages.len());
        let mut top = 0.0f32;
        let mut max_width = 0.0f32;

        for page in pages {
            let pw = page.pixel_size[0].max(1.0);
            let ph = page.pixel_size[1].max(1.0);
            let base_scale = match fit {
                FitMode::FitHeight => (vh / ph).min(vw / pw),
                FitMode::FitWidth => vw / pw,
                FitMode::Original => 1.0,
            };
            let safe_scale = if base_scale.is_finite() && base_scale > 0.0 {
                base_scale * safe_zoom
            } else {
                safe_zoom
            };
            let width = (pw * safe_scale).max(1.0);
            let height = (ph * safe_scale).max(1.0);

            widths.push(width);
            heights.push(height);
            tops.push(top);
            top += height;
            max_width = max_width.max(width);
        }

        Self {
            strip_width: max_width,
            widths,
            heights,
            tops,
            total_height: top,
        }
    }

    pub fn page_index_containing_y(&self, y: f32) -> usize {
        if self.tops.is_empty() {
            return 0;
        }
        let mut low = 0usize;
        let mut high = self.tops.len() - 1;
        let mut result = 0usize;
        while low <= high {
            let mid = (low + high) / 2;
            if self.tops[mid] <= y {
                result = mid;
                low = mid + 1;
            } else {
                if mid == 0 {
                    break;
                }
                high = mid - 1;
            }
        }
        result
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReaderClickAction {
    Previous,
    Next,
    None,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReaderSideZone {
    Left,
    Middle,
    Right,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReaderScrollAxis {
    Horizontal,
    Vertical,
}

pub struct ReaderInteraction;

impl ReaderInteraction {
    pub const SIDE_ZONE_FRACTION: f32 = 1.0 / 3.0;

    pub fn side_zone(x: f32, width: f32) -> ReaderSideZone {
        if width <= 1.0 || !x.is_finite() || x < 0.0 || x > width {
            return ReaderSideZone::Middle;
        }
        let fraction = x / width;
        if fraction < Self::SIDE_ZONE_FRACTION {
            ReaderSideZone::Left
        } else if fraction > 1.0 - Self::SIDE_ZONE_FRACTION {
            ReaderSideZone::Right
        } else {
            ReaderSideZone::Middle
        }
    }

    pub fn click_action(x: f32, width: f32, direction: ReadingDirection) -> ReaderClickAction {
        match Self::side_zone(x, width) {
            ReaderSideZone::Left => {
                if direction == ReadingDirection::Rtl {
                    ReaderClickAction::Next
                } else {
                    ReaderClickAction::Previous
                }
            }
            ReaderSideZone::Right => {
                if direction == ReadingDirection::Rtl {
                    ReaderClickAction::Previous
                } else {
                    ReaderClickAction::Next
                }
            }
            ReaderSideZone::Middle => ReaderClickAction::None,
        }
    }

    /// In RTL the next page enters from the left, so the push direction is
    /// mirrored relative to LTR.
    pub fn comes_from_right(moving_forward: bool, direction: ReadingDirection) -> bool {
        moving_forward != (direction == ReadingDirection::Rtl)
    }

    #[allow(dead_code)]
    pub fn scroll_axis(delta_x: f32, delta_y: f32) -> ReaderScrollAxis {
        if !delta_x.is_finite() || !delta_y.is_finite() {
            return ReaderScrollAxis::Vertical;
        }
        if delta_x.abs() > delta_y.abs() * 1.15 {
            ReaderScrollAxis::Horizontal
        } else {
            ReaderScrollAxis::Vertical
        }
    }

    pub fn page_index(text: &str, page_count: usize) -> Option<usize> {
        if page_count == 0 {
            return None;
        }
        let number: usize = text.trim().parse().ok()?;
        if (1..=page_count).contains(&number) {
            Some(number - 1)
        } else {
            None
        }
    }

    pub fn is_next_for_arrow(direction: ReadingDirection, is_left: bool) -> bool {
        match (direction, is_left) {
            (ReadingDirection::Ltr, false) => true,
            (ReadingDirection::Ltr, true) => false,
            (ReadingDirection::Rtl, true) => true,
            (ReadingDirection::Rtl, false) => false,
        }
    }

    pub fn wheel_step_is_next(
        delta: f32,
        axis: ReaderScrollAxis,
        direction: ReadingDirection,
    ) -> bool {
        match axis {
            ReaderScrollAxis::Horizontal => {
                // Positive delta shifts left/forward on natural scroll or right swipe
                let moving_right = delta < 0.0;
                match direction {
                    ReadingDirection::Ltr => moving_right,
                    ReadingDirection::Rtl => !moving_right,
                }
            }
            ReaderScrollAxis::Vertical => delta < 0.0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReaderKeyCommand {
    PageLeft,
    PageRight,
    PageForward,
    PageBackward,
    ChapterForward,
    ChapterBackward,
    ChapterList,
    FirstPage,
    LastPage,
    ScreenForward,
    ScreenBackward,
    Layout(LayoutMode),
    ToggleDirection,
    ToggleCoverPageOffset,
    Fit(FitMode),
    ZoomIn,
    ZoomOut,
    ResetZoom,
    ToggleFullScreen,
    ToggleHelp,
    PageEntry,
    Close,
}

#[allow(dead_code)]
impl ReaderKeyCommand {
    pub fn allows_key_repeat(self) -> bool {
        matches!(self, ReaderKeyCommand::ZoomIn | ReaderKeyCommand::ZoomOut)
    }
}

pub struct ReaderShortcuts;

impl ReaderShortcuts {
    pub fn is_help_key(
        ev: &KeyEvent,
        physical: Option<PhysicalKeyCode>,
        key_base: Option<char>,
    ) -> bool {
        if matches!(physical, Some(PhysicalKeyCode::Slash)) {
            return true;
        }
        if matches!(physical, Some(PhysicalKeyCode::Digit7)) && ev.mods.shift {
            return true;
        }
        if key_base == Some('/') {
            return true;
        }
        matches!(&ev.key, Key::Text(t) if t == "?" || t == "/")
    }

    pub fn command(
        ev: &KeyEvent,
        physical: Option<PhysicalKeyCode>,
        key_base: Option<char>,
        layout_mode: LayoutMode,
    ) -> Option<ReaderKeyCommand> {
        let m: Mods = ev.mods;
        if m.alt {
            return None;
        }

        // macOS: Ctrl+Cmd+F -> FullScreen. Elsewhere Ctrl *is* the primary `cmd` modifier.
        if cfg!(target_os = "macos") && m.cmd && m.ctrl {
            if matches!(physical, Some(PhysicalKeyCode::KeyF)) || key_base == Some('f') {
                return Some(ReaderKeyCommand::ToggleFullScreen);
            }
            return None;
        }

        if cfg!(target_os = "macos") && m.ctrl {
            return None;
        }

        if m.cmd {
            match (&ev.key, physical) {
                (Key::Left, _) | (_, Some(PhysicalKeyCode::ArrowLeft)) => {
                    return Some(ReaderKeyCommand::ChapterBackward);
                }
                (Key::Right, _) | (_, Some(PhysicalKeyCode::ArrowRight)) => {
                    return Some(ReaderKeyCommand::ChapterForward);
                }
                (Key::Command('=' | '+'), _) | (_, Some(PhysicalKeyCode::Equal)) => {
                    return Some(ReaderKeyCommand::ZoomIn);
                }
                (Key::Command('-' | '_'), _) | (_, Some(PhysicalKeyCode::Minus)) => {
                    return Some(ReaderKeyCommand::ZoomOut);
                }
                (Key::Command('0'), _) | (_, Some(PhysicalKeyCode::Digit0)) => {
                    return Some(ReaderKeyCommand::ResetZoom);
                }
                (Key::Command('g' | 'G'), _) | (_, Some(PhysicalKeyCode::KeyG)) => {
                    return Some(ReaderKeyCommand::PageEntry);
                }
                (Key::Command('w' | 'W'), _) | (_, Some(PhysicalKeyCode::KeyW)) if m.shift => {
                    return Some(ReaderKeyCommand::Close);
                }
                (Key::Command('/' | '?'), _) | (_, Some(PhysicalKeyCode::Slash)) => {
                    return Some(ReaderKeyCommand::ToggleHelp);
                }
                _ => return None,
            }
        }

        // Non-modified (or Shift-modified) keys, matched by physical position first
        if let Some(phys) = physical {
            match phys {
                PhysicalKeyCode::Escape => return Some(ReaderKeyCommand::Close),
                PhysicalKeyCode::ArrowLeft => return Some(ReaderKeyCommand::PageLeft),
                PhysicalKeyCode::ArrowRight => return Some(ReaderKeyCommand::PageRight),
                PhysicalKeyCode::ArrowDown => {
                    return if layout_mode == LayoutMode::Webtoon {
                        None
                    } else {
                        Some(ReaderKeyCommand::ScreenForward)
                    };
                }
                PhysicalKeyCode::ArrowUp => {
                    return if layout_mode == LayoutMode::Webtoon {
                        None
                    } else {
                        Some(ReaderKeyCommand::ScreenBackward)
                    };
                }
                PhysicalKeyCode::KeyA => return Some(ReaderKeyCommand::PageLeft),
                PhysicalKeyCode::KeyD => return Some(ReaderKeyCommand::PageRight),
                PhysicalKeyCode::KeyJ => return Some(ReaderKeyCommand::PageForward),
                PhysicalKeyCode::KeyK => return Some(ReaderKeyCommand::PageBackward),
                PhysicalKeyCode::Comma => return Some(ReaderKeyCommand::PageBackward),
                PhysicalKeyCode::Period => return Some(ReaderKeyCommand::PageForward),
                PhysicalKeyCode::Space => {
                    return Some(if m.shift {
                        ReaderKeyCommand::ScreenBackward
                    } else {
                        ReaderKeyCommand::ScreenForward
                    });
                }
                PhysicalKeyCode::PageDown => return Some(ReaderKeyCommand::ScreenForward),
                PhysicalKeyCode::PageUp => return Some(ReaderKeyCommand::ScreenBackward),
                PhysicalKeyCode::Home => return Some(ReaderKeyCommand::FirstPage),
                PhysicalKeyCode::End => return Some(ReaderKeyCommand::LastPage),
                PhysicalKeyCode::BracketLeft => return Some(ReaderKeyCommand::ChapterBackward),
                PhysicalKeyCode::BracketRight => return Some(ReaderKeyCommand::ChapterForward),
                PhysicalKeyCode::KeyL => return Some(ReaderKeyCommand::ChapterList),
                PhysicalKeyCode::Digit1 => {
                    return Some(ReaderKeyCommand::Layout(LayoutMode::Single));
                }
                PhysicalKeyCode::Digit2 => {
                    return Some(ReaderKeyCommand::Layout(LayoutMode::Spread));
                }
                PhysicalKeyCode::Digit3 => {
                    return Some(ReaderKeyCommand::Layout(LayoutMode::Webtoon));
                }
                PhysicalKeyCode::KeyT => {
                    return (layout_mode != LayoutMode::Webtoon)
                        .then_some(ReaderKeyCommand::ToggleDirection);
                }
                PhysicalKeyCode::KeyC => {
                    return (layout_mode == LayoutMode::Spread)
                        .then_some(ReaderKeyCommand::ToggleCoverPageOffset);
                }
                PhysicalKeyCode::KeyH => {
                    return Some(ReaderKeyCommand::Fit(FitMode::FitHeight));
                }
                PhysicalKeyCode::KeyW => {
                    return Some(ReaderKeyCommand::Fit(FitMode::FitWidth));
                }
                PhysicalKeyCode::KeyO => {
                    return Some(ReaderKeyCommand::Fit(FitMode::Original));
                }
                PhysicalKeyCode::KeyF | PhysicalKeyCode::F11 => {
                    return Some(ReaderKeyCommand::ToggleFullScreen);
                }
                PhysicalKeyCode::KeyG => return Some(ReaderKeyCommand::PageEntry),
                PhysicalKeyCode::Digit0 => return Some(ReaderKeyCommand::ResetZoom),
                PhysicalKeyCode::Minus | PhysicalKeyCode::NumpadSubtract => {
                    return Some(ReaderKeyCommand::ZoomOut);
                }
                PhysicalKeyCode::Equal | PhysicalKeyCode::NumpadAdd => {
                    return Some(ReaderKeyCommand::ZoomIn);
                }
                PhysicalKeyCode::Slash => return Some(ReaderKeyCommand::ToggleHelp),
                PhysicalKeyCode::Digit7 if m.shift => return Some(ReaderKeyCommand::ToggleHelp),
                _ => {}
            }
        }

        // Fallback for synthetic/scripted key events without physical key codes
        match &ev.key {
            Key::Escape => Some(ReaderKeyCommand::Close),
            Key::Left => Some(ReaderKeyCommand::PageLeft),
            Key::Right => Some(ReaderKeyCommand::PageRight),
            Key::Down => {
                (layout_mode != LayoutMode::Webtoon).then_some(ReaderKeyCommand::ScreenForward)
            }
            Key::Up => {
                (layout_mode != LayoutMode::Webtoon).then_some(ReaderKeyCommand::ScreenBackward)
            }
            Key::PageDown => Some(ReaderKeyCommand::ScreenForward),
            Key::PageUp => Some(ReaderKeyCommand::ScreenBackward),
            Key::Home => Some(ReaderKeyCommand::FirstPage),
            Key::End => Some(ReaderKeyCommand::LastPage),
            Key::Text(s) => match s.as_str() {
                "a" | "A" => Some(ReaderKeyCommand::PageLeft),
                "d" | "D" => Some(ReaderKeyCommand::PageRight),
                "j" | "J" => Some(ReaderKeyCommand::PageForward),
                "k" | "K" => Some(ReaderKeyCommand::PageBackward),
                "," => Some(ReaderKeyCommand::PageBackward),
                "." => Some(ReaderKeyCommand::PageForward),
                " " => Some(if m.shift {
                    ReaderKeyCommand::ScreenBackward
                } else {
                    ReaderKeyCommand::ScreenForward
                }),
                "[" => Some(ReaderKeyCommand::ChapterBackward),
                "]" => Some(ReaderKeyCommand::ChapterForward),
                "l" | "L" => Some(ReaderKeyCommand::ChapterList),
                "1" => Some(ReaderKeyCommand::Layout(LayoutMode::Single)),
                "2" => Some(ReaderKeyCommand::Layout(LayoutMode::Spread)),
                "3" => Some(ReaderKeyCommand::Layout(LayoutMode::Webtoon)),
                "t" | "T" => (layout_mode != LayoutMode::Webtoon)
                    .then_some(ReaderKeyCommand::ToggleDirection),
                "c" | "C" => (layout_mode == LayoutMode::Spread)
                    .then_some(ReaderKeyCommand::ToggleCoverPageOffset),
                "h" | "H" => Some(ReaderKeyCommand::Fit(FitMode::FitHeight)),
                "w" | "W" => Some(ReaderKeyCommand::Fit(FitMode::FitWidth)),
                "o" | "O" => Some(ReaderKeyCommand::Fit(FitMode::Original)),
                "f" | "F" => Some(ReaderKeyCommand::ToggleFullScreen),
                "g" | "G" => Some(ReaderKeyCommand::PageEntry),
                "0" => Some(ReaderKeyCommand::ResetZoom),
                "-" => Some(ReaderKeyCommand::ZoomOut),
                "=" | "+" => Some(ReaderKeyCommand::ZoomIn),
                "?" | "/" => Some(ReaderKeyCommand::ToggleHelp),
                _ => None,
            },
            _ => None,
        }
    }
}
