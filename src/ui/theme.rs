use crate::core::image_pipeline::{ThumbnailProvider, ThumbnailState};
use crate::core::localization::{LocKey, t};
use crate::models::{PageSource, ReadingStatus};
use crate::state::AppState;
use rune::{
    Color, Cursor, Curve, Easing, El, Family, Icon, Path, Shape, Spring, SurfaceFit, TextStyle, Tx,
    el, icon, row, text,
};

pub struct Theme;

impl Theme {
    // Colors in Rune are linear-light (`r, g, b` in 0..=1). Constants below are exact sRGB-decoded
    // values matching Komafold's dark studio palette (#0b0c0e, #16171a, #e8523a vermilion, etc.).
    pub const BACKGROUND: Color = Color {
        r: 0.00335,
        g: 0.00351,
        b: 0.00420,
        a: 1.0,
    };
    pub const BACKGROUND_DEEP: Color = Color {
        r: 0.00209,
        g: 0.00217,
        b: 0.00256,
        a: 1.0,
    };
    pub const PANEL: Color = Color {
        r: 0.00802,
        g: 0.00857,
        b: 0.01033,
        a: 1.0,
    };
    pub const PANEL_STRONG: Color = Color {
        r: 0.01298,
        g: 0.01370,
        b: 0.01681,
        a: 1.0,
    };
    pub const READER_BACKGROUND: Color = Color {
        r: 0.00155,
        g: 0.00155,
        b: 0.00186,
        a: 1.0,
    };

    pub const STROKE: Color = Color {
        r: 1.0,
        g: 1.0,
        b: 1.0,
        a: 0.075,
    };
    pub const STROKE_STRONG: Color = Color {
        r: 1.0,
        g: 1.0,
        b: 1.0,
        a: 0.14,
    };

    pub const TEXT_PRIMARY: Color = Color {
        r: 0.8963,
        g: 0.8963,
        b: 0.8963,
        a: 1.0,
    };
    pub const TEXT_SECONDARY: Color = Color {
        r: 0.3663,
        g: 0.3663,
        b: 0.3663,
        a: 1.0,
    };
    pub const TEXT_TERTIARY: Color = Color {
        r: 0.1470,
        g: 0.1470,
        b: 0.1470,
        a: 1.0,
    };

    pub const ACCENT: Color = Color {
        r: 0.8069,
        g: 0.0844,
        b: 0.0423,
        a: 1.0,
    };
    pub const ACCENT_SOFT: Color = Color {
        r: 0.9560,
        g: 0.1946,
        b: 0.0844,
        a: 1.0,
    };
    pub const ACCENT_OBI_DARK: Color = Color {
        r: 0.4851,
        g: 0.0252,
        b: 0.0075,
        a: 1.0,
    };
    pub const MINT: Color = Color {
        r: 0.1470,
        g: 0.6514,
        b: 0.4397,
        a: 1.0,
    };

    pub const SPRING: Spring = Spring::new(0.36, 0.18);
    pub const SNAPPY: Spring = Spring::new(0.24, 0.14);

    #[inline]
    pub fn rgb(r: f32, g: f32, b: f32) -> Color {
        Color::p3(r, g, b)
    }

    #[inline]
    pub fn rgba(r: f32, g: f32, b: f32, a: f32) -> Color {
        Color::p3a(r, g, b, a)
    }

    pub fn serif_family() -> Family {
        Family::Named("New York, Georgia, Times, serif")
    }

    pub fn ui_font(size: f32, weight: f32) -> TextStyle {
        TextStyle::new(size, weight)
    }

    pub fn rounded_font(size: f32, weight: f32) -> TextStyle {
        TextStyle::new(size, weight).family(Family::Named("SF Pro Rounded, Inter, sans-serif"))
    }

    pub fn serif_font(size: f32, weight: f32) -> TextStyle {
        TextStyle::new(size, weight).family(Self::serif_family())
    }

    pub fn mono_font(size: f32, weight: f32) -> TextStyle {
        TextStyle::new(size, weight).family(Family::Mono)
    }

    pub fn hue_for(s: &str) -> f32 {
        let mut val: u32 = 0;
        for ch in s.chars() {
            val = val.wrapping_add(ch as u32);
        }
        (val % 360) as f32 / 360.0
    }

    /// HSV -> RGB helper for deterministic title placeholders.
    pub fn hsv(h: f32, s: f32, v: f32) -> Color {
        let h6 = (h.rem_euclid(1.0)) * 6.0;
        let i = h6.floor() as i32;
        let f = h6 - i as f32;
        let p = v * (1.0 - s);
        let q = v * (1.0 - s * f);
        let t = v * (1.0 - s * (1.0 - f));
        let (r, g, b) = match i % 6 {
            0 => (v, t, p),
            1 => (q, v, p),
            2 => (p, v, t),
            3 => (p, q, v),
            4 => (t, p, v),
            _ => (v, p, q),
        };
        Self::rgb(r, g, b)
    }

    pub fn kit() -> rune_kit::Kit {
        let mut k = rune_kit::Kit::neutral(true);
        k.c.bg_base = Self::BACKGROUND;
        k.c.bg_deep = Self::BACKGROUND_DEEP;
        k.c.layer_01 = Self::PANEL;
        k.c.layer_02 = Self::PANEL_STRONG;
        k.c.bg_accent = Self::ACCENT;
        k.c.border_focus = Self::ACCENT;
        k.c.border_base = Self::STROKE;
        k.c.border_strong = Self::STROKE_STRONG;
        k.c.text_base = Self::TEXT_PRIMARY;
        k.c.text_muted = Self::TEXT_SECONDARY;
        k.c.text_weak = Self::TEXT_TERTIARY;
        k.radius.sm = 6.0;
        k.radius.md = 8.0;
        k.radius.lg = 12.0;
        k
    }
}

#[allow(dead_code)]
pub mod icons {
    use super::Icon;

    pub static SIDEBAR_LEFT: Icon = Icon {
        name: "komafold-sidebar-left",
        view: 16.0,
        body: r#"<rect x="2" y="2.5" width="12" height="11" rx="2" stroke="currentColor" stroke-width="1.3"/><line x1="6" y1="2.5" x2="6" y2="13.5" stroke="currentColor" stroke-width="1.3"/>"#,
    };

    pub static CHEVRON_DOWN: Icon = Icon {
        name: "komafold-chevron-down",
        view: 16.0,
        body: r#"<path d="M3.5 6L8 10.5L12.5 6" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"/>"#,
    };

    pub static BOOKS_STACK: Icon = Icon {
        name: "komafold-books-stack",
        view: 16.0,
        body: r#"<rect x="2.2" y="2.8" width="3.2" height="10.4" rx="0.8" stroke="currentColor" stroke-width="1.2"/><rect x="6.4" y="2.2" width="3.2" height="11" rx="0.8" stroke="currentColor" stroke-width="1.2"/><path d="M10.8 3.2L13.6 2.8L14.4 13L11.6 13.4Z" stroke="currentColor" stroke-width="1.2" stroke-linejoin="round"/>"#,
    };

    pub static TRASH: Icon = Icon {
        name: "komafold-trash",
        view: 16.0,
        body: r#"<path d="M3 4.5H13M6 4.5V3C6 2.45 6.45 2 7 2H9C9.55 2 10 2.45 10 3V4.5M4.5 4.5L5.2 12.6C5.25 13.15 5.7 13.5 6.25 13.5H9.75C10.3 13.5 10.75 13.15 10.8 12.6L11.5 4.5" stroke="currentColor" stroke-width="1.2" stroke-linecap="round" stroke-linejoin="round"/>"#,
    };

    pub static FOLDER: Icon = Icon {
        name: "komafold-folder",
        view: 16.0,
        body: r#"<path d="M2 4.5C2 3.67 2.67 3 3.5 3H6.3L7.8 4.8H12.5C13.33 4.8 14 5.47 14 6.3V11.5C14 12.33 13.33 13 12.5 13H3.5C2.67 13 2 12.33 2 11.5V4.5Z" fill="currentColor"/>"#,
    };

    pub static FOLDER_OUTLINE: Icon = Icon {
        name: "komafold-folder-outline",
        view: 16.0,
        body: r#"<path d="M2 4.5C2 3.67 2.67 3 3.5 3H6.3L7.8 4.8H12.5C13.33 4.8 14 5.47 14 6.3V11.5C14 12.33 13.33 13 12.5 13H3.5C2.67 13 2 12.33 2 11.5V4.5Z" stroke="currentColor" stroke-width="1.2"/>"#,
    };

    pub static FOLDER_PLUS: Icon = Icon {
        name: "komafold-folder-plus",
        view: 16.0,
        body: r#"<path d="M2 4.5C2 3.67 2.67 3 3.5 3H6.3L7.8 4.8H12.5C13.33 4.8 14 5.47 14 6.3V11.5C14 12.33 13.33 13 12.5 13H3.5C2.67 13 2 12.33 2 11.5V4.5Z" stroke="currentColor" stroke-width="1.3"/><path d="M8 7V10.5M6.25 8.75H9.75" stroke="currentColor" stroke-width="1.3" stroke-linecap="round"/>"#,
    };

    pub static FOLDER_QUESTION: Icon = Icon {
        name: "komafold-folder-question",
        view: 16.0,
        body: r#"<path d="M2 4.5C2 3.67 2.67 3 3.5 3H6.3L7.8 4.8H12.5C13.33 4.8 14 5.47 14 6.3V11.5C14 12.33 13.33 13 12.5 13H3.5C2.67 13 2 12.33 2 11.5V4.5Z" stroke="currentColor" stroke-width="1.2"/><path d="M7.1 7.4C7.1 6.8 7.5 6.4 8.05 6.4C8.6 6.4 9 6.75 9 7.25C9 7.8 8.3 8.05 8.05 8.55V9.1M8.05 10.6V10.7" stroke="currentColor" stroke-width="1.2" stroke-linecap="round"/>"#,
    };

    pub static QUESTION_CIRCLE: Icon = Icon {
        name: "komafold-question-circle",
        view: 16.0,
        body: r#"<circle cx="8" cy="8" r="6" stroke="currentColor" stroke-width="1.2"/><path d="M6.7 6.3C6.7 5.55 7.3 5 8.05 5C8.8 5 9.4 5.5 9.4 6.2C9.4 6.9 8.4 7.2 8.05 7.9V8.7M8.05 10.8V11" stroke="currentColor" stroke-width="1.3" stroke-linecap="round"/>"#,
    };

    pub static BOLT: Icon = Icon {
        name: "komafold-bolt",
        view: 16.0,
        body: r#"<path d="M9.2 1.8L3.6 9H7.7L6.8 14.2L12.4 7H8.3L9.2 1.8Z" fill="currentColor"/>"#,
    };

    pub static ARROW_RIGHT: Icon = Icon {
        name: "komafold-arrow-right",
        view: 16.0,
        body: r#"<path d="M3 8H13M9 4L13 8L9 12" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"/>"#,
    };

    pub static ARROW_LEFT: Icon = Icon {
        name: "komafold-arrow-left",
        view: 16.0,
        body: r#"<path d="M13 8H3M7 4L3 8L7 12" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"/>"#,
    };

    pub static CHEVRON_LEFT: Icon = Icon {
        name: "komafold-chevron-left",
        view: 16.0,
        body: r#"<path d="M10 3.5L5.5 8L10 12.5" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"/>"#,
    };

    pub static CHEVRON_RIGHT: Icon = Icon {
        name: "komafold-chevron-right",
        view: 16.0,
        body: r#"<path d="M6 3.5L10.5 8L6 12.5" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"/>"#,
    };

    pub static CHEVRON_UP_DOWN: Icon = Icon {
        name: "komafold-chevron-up-down",
        view: 16.0,
        body: r#"<path d="M5 6.2L8 3.2L11 6.2M5 9.8L8 12.8L11 9.8" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" stroke-linejoin="round"/>"#,
    };

    pub static REFRESH: Icon = Icon {
        name: "komafold-refresh",
        view: 16.0,
        body: r#"<path d="M13 4.5V7.5H10M3 11.5V8.5H6M4.1 6.2A4.8 4.8 0 0 1 12.4 5.5L13 7.5M11.9 9.8A4.8 4.8 0 0 1 3.6 10.5L3 8.5" stroke="currentColor" stroke-width="1.35" stroke-linecap="round" stroke-linejoin="round"/>"#,
    };

    pub static ELLIPSIS: Icon = Icon {
        name: "komafold-ellipsis",
        view: 16.0,
        body: r#"<circle cx="3.5" cy="8" r="1.2" fill="currentColor"/><circle cx="8" cy="8" r="1.2" fill="currentColor"/><circle cx="12.5" cy="8" r="1.2" fill="currentColor"/>"#,
    };

    pub static SORT_ARROWS: Icon = Icon {
        name: "komafold-sort",
        view: 16.0,
        body: r#"<path d="M5.2 3V13M5.2 3L3 5.2M5.2 3L7.4 5.2M10.8 13V3M10.8 13L8.6 10.8M10.8 13L13 10.8" stroke="currentColor" stroke-width="1.35" stroke-linecap="round" stroke-linejoin="round"/>"#,
    };

    pub static ARROW_UP: Icon = Icon {
        name: "komafold-arrow-up",
        view: 16.0,
        body: r#"<path d="M8 12.5V3.5M4.5 7L8 3.5L11.5 7" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"/>"#,
    };

    pub static ARROW_DOWN: Icon = Icon {
        name: "komafold-arrow-down",
        view: 16.0,
        body: r#"<path d="M8 3.5V12.5M4.5 9L8 12.5L11.5 9" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"/>"#,
    };

    pub static PLUS: Icon = Icon {
        name: "komafold-plus",
        view: 16.0,
        body: r#"<path d="M8 3.2V12.8M3.2 8H12.8" stroke="currentColor" stroke-width="1.6" stroke-linecap="round"/>"#,
    };

    pub static MINUS: Icon = Icon {
        name: "komafold-minus",
        view: 16.0,
        body: r#"<path d="M3.2 8H12.8" stroke="currentColor" stroke-width="1.6" stroke-linecap="round"/>"#,
    };

    pub static BOOK_FILL: Icon = Icon {
        name: "komafold-book-fill",
        view: 16.0,
        body: r#"<path d="M2.2 3.4C2.2 3.1 2.45 2.85 2.75 2.9C4.9 3.15 6.7 3.7 7.6 4.4V13.1C6.5 12.4 4.7 11.95 2.75 11.75C2.45 11.72 2.2 11.48 2.2 11.18V3.4ZM8.4 4.4C9.3 3.7 11.1 3.15 13.25 2.9C13.55 2.85 13.8 3.1 13.8 3.4V11.18C13.8 11.48 13.55 11.72 13.25 11.75C11.3 11.95 9.5 12.4 8.4 13.1V4.4Z" fill="currentColor"/>"#,
    };

    pub static BOOK_CLOSED: Icon = Icon {
        name: "komafold-book-closed",
        view: 16.0,
        body: r#"<path d="M3.5 2.5H11.5C12.33 2.5 13 3.17 13 4V13.5H4.8C4.08 13.5 3.5 12.92 3.5 12.2V2.5ZM3.5 11.2H13" stroke="currentColor" stroke-width="1.2" stroke-linejoin="round"/>"#,
    };

    pub static BOOKMARK_FILL: Icon = Icon {
        name: "komafold-bookmark-fill",
        view: 16.0,
        body: r#"<path d="M4.2 2.5C4.2 2.2 4.45 2 4.75 2H11.25C11.55 2 11.8 2.2 11.8 2.5V13.8L8 11.1L4.2 13.8V2.5Z" fill="currentColor"/>"#,
    };

    pub static PHOTO_STACK: Icon = Icon {
        name: "komafold-photo-stack",
        view: 16.0,
        body: r#"<rect x="2" y="4.5" width="9.5" height="9" rx="1.4" stroke="currentColor" stroke-width="1.2"/><path d="M4.5 2.5H12.5C13.3 2.5 14 3.2 14 4V11.5" stroke="currentColor" stroke-width="1.2" stroke-linecap="round"/><path d="M3.5 11.5L5.8 8.8L7.6 10.6L9.1 9.1L10.5 11.5" stroke="currentColor" stroke-width="1.1" stroke-linecap="round" stroke-linejoin="round"/>"#,
    };

    pub static LAYOUT_SINGLE: Icon = Icon {
        name: "komafold-layout-single",
        view: 16.0,
        body: r#"<rect x="4" y="2" width="8" height="12" rx="1.5" stroke="currentColor" stroke-width="1.35"/>"#,
    };

    pub static LAYOUT_SPREAD: Icon = Icon {
        name: "komafold-layout-spread",
        view: 16.0,
        body: r#"<rect x="1.8" y="3" width="12.4" height="10" rx="1.5" stroke="currentColor" stroke-width="1.3"/><line x1="8" y1="3" x2="8" y2="13" stroke="currentColor" stroke-width="1.2"/>"#,
    };

    pub static LAYOUT_WEBTOON: Icon = Icon {
        name: "komafold-layout-webtoon",
        view: 16.0,
        body: r#"<rect x="3.8" y="1.8" width="8.4" height="5.2" rx="1.1" stroke="currentColor" stroke-width="1.25"/><rect x="3.8" y="9" width="8.4" height="5.2" rx="1.1" stroke="currentColor" stroke-width="1.25"/>"#,
    };

    pub static FIT_HEIGHT: Icon = Icon {
        name: "komafold-fit-height",
        view: 16.0,
        body: r#"<path d="M8 2.2V13.8M5.2 4.8L8 2L10.8 4.8M5.2 11.2L8 14L10.8 11.2" stroke="currentColor" stroke-width="1.35" stroke-linecap="round" stroke-linejoin="round"/>"#,
    };

    pub static FIT_WIDTH: Icon = Icon {
        name: "komafold-fit-width",
        view: 16.0,
        body: r#"<path d="M2.2 8H13.8M4.8 5.2L2 8L4.8 10.8M11.2 5.2L14 8L11.2 10.8" stroke="currentColor" stroke-width="1.35" stroke-linecap="round" stroke-linejoin="round"/>"#,
    };

    pub static FIT_ORIGINAL: Icon = Icon {
        name: "komafold-fit-original",
        view: 16.0,
        body: r#"<rect x="2.2" y="2.2" width="11.6" height="11.6" rx="2" stroke="currentColor" stroke-width="1.25"/><path d="M7.2 6.2L8.4 5.2V10.8" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" stroke-linejoin="round"/>"#,
    };

    pub static BACKWARD_END: Icon = Icon {
        name: "komafold-backward-end",
        view: 16.0,
        body: r#"<rect x="2.6" y="3.5" width="1.8" height="9" rx="0.6" fill="currentColor"/><path d="M13.2 4L6.2 8L13.2 12V4Z" fill="currentColor"/>"#,
    };

    pub static FORWARD_END: Icon = Icon {
        name: "komafold-forward-end",
        view: 16.0,
        body: r#"<rect x="11.6" y="3.5" width="1.8" height="9" rx="0.6" fill="currentColor"/><path d="M2.8 4L9.8 8L2.8 12V4Z" fill="currentColor"/>"#,
    };

    pub static LIST_BULLET: Icon = Icon {
        name: "komafold-list",
        view: 16.0,
        body: r#"<circle cx="3" cy="4.2" r="1" fill="currentColor"/><circle cx="3" cy="8" r="1" fill="currentColor"/><circle cx="3" cy="11.8" r="1" fill="currentColor"/><line x1="6" y1="4.2" x2="13.5" y2="4.2" stroke="currentColor" stroke-width="1.4" stroke-linecap="round"/><line x1="6" y1="8" x2="13.5" y2="8" stroke="currentColor" stroke-width="1.4" stroke-linecap="round"/><line x1="6" y1="11.8" x2="13.5" y2="11.8" stroke="currentColor" stroke-width="1.4" stroke-linecap="round"/>"#,
    };

    pub static EXPAND_DIAGONAL: Icon = Icon {
        name: "komafold-expand",
        view: 16.0,
        body: r#"<path d="M9.5 2.8H13.2V6.5M13 3L9.2 6.8M6.5 13.2H2.8V9.5M3 13L6.8 9.2" stroke="currentColor" stroke-width="1.35" stroke-linecap="round" stroke-linejoin="round"/>"#,
    };

    pub static SHRINK_DIAGONAL: Icon = Icon {
        name: "komafold-shrink",
        view: 16.0,
        body: r#"<path d="M13 6.5H9.5V3M9.8 6.2L13.4 2.6M3 9.5H6.5V13M6.2 9.8L2.6 13.4" stroke="currentColor" stroke-width="1.35" stroke-linecap="round" stroke-linejoin="round"/>"#,
    };

    pub static CHECK_CIRCLE_FILL: Icon = Icon {
        name: "komafold-check-circle-fill",
        view: 16.0,
        body: r##"<circle cx="8" cy="8" r="6.2" fill="currentColor"/><path d="M5.2 8.2L7.1 10.1L11 6.1" stroke="#0b0b0d" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"/>"##,
    };

    pub static INFO_CIRCLE: Icon = Icon {
        name: "komafold-info-circle",
        view: 16.0,
        body: r#"<circle cx="8" cy="8" r="6" stroke="currentColor" stroke-width="1.2"/><line x1="8" y1="7.2" x2="8" y2="11.2" stroke="currentColor" stroke-width="1.35" stroke-linecap="round"/><circle cx="8" cy="5" r="0.8" fill="currentColor"/>"#,
    };

    pub static KEYBOARD: Icon = Icon {
        name: "komafold-keyboard",
        view: 16.0,
        body: r#"<rect x="1.5" y="3.5" width="13" height="9" rx="1.6" stroke="currentColor" stroke-width="1.2"/><path d="M4.2 6.5H5.2M7.5 6.5H8.5M10.8 6.5H11.8M5 9.5H11" stroke="currentColor" stroke-width="1.3" stroke-linecap="round"/>"#,
    };

    pub static MOUSE: Icon = Icon {
        name: "komafold-mouse",
        view: 16.0,
        body: r#"<rect x="4.5" y="1.8" width="7" height="12.4" rx="3.5" stroke="currentColor" stroke-width="1.2"/><line x1="8" y1="4.4" x2="8" y2="6.8" stroke="currentColor" stroke-width="1.3" stroke-linecap="round"/>"#,
    };

    pub static TRIANGLE_WARN: Icon = Icon {
        name: "komafold-warn",
        view: 16.0,
        body: r##"<path d="M8 2.2L14.2 13H1.8L8 2.2Z" fill="currentColor"/><line x1="8" y1="6.4" x2="8" y2="9.6" stroke="#0b0b0d" stroke-width="1.35" stroke-linecap="round"/><circle cx="8" cy="11.3" r="0.75" fill="#0b0b0d"/>"##,
    };

    pub static CLOSE: Icon = Icon {
        name: "komafold-close",
        view: 16.0,
        body: r#"<path d="M4.2 4.2L11.8 11.8M11.8 4.2L4.2 11.8" stroke="currentColor" stroke-width="1.5" stroke-linecap="round"/>"#,
    };

    pub static SEARCH: Icon = Icon {
        name: "komafold-search",
        view: 16.0,
        body: r#"<circle cx="7" cy="7" r="4.6" stroke="currentColor" stroke-width="1.4"/><path d="M10.4 10.4L13.8 13.8" stroke="currentColor" stroke-width="1.5" stroke-linecap="round"/>"#,
    };

    pub static CIRCLE_X: Icon = Icon {
        name: "komafold-circle-x",
        view: 16.0,
        body: r#"<circle cx="8" cy="8" r="6" fill="currentColor" fill-opacity="0.25"/><path d="M5.8 5.8L10.2 10.2M10.2 5.8L5.8 10.2" stroke="currentColor" stroke-width="1.3" stroke-linecap="round"/>"#,
    };
}

/// Komafold's signature logo mark: cream/parchment card, top-left highlight,
/// vermilion obi band at the bottom, and the rounded "H" monogram.
pub fn logo_mark(size: f32) -> El {
    let corner_radius = size * 0.2245;
    let monogram_size = size * 0.607;
    let obi_height = size * 0.24;

    let stem = 0.257f32;
    let bar_top = 0.385f32;
    let bar_bottom = 0.615f32;
    let pts = [
        [0.0, 1.0],
        [0.0, 0.0],
        [stem, 0.0],
        [stem, bar_top],
        [1.0 - stem, bar_top],
        [1.0 - stem, 0.0],
        [1.0, 0.0],
        [1.0, 1.0],
        [1.0 - stem, 1.0],
        [1.0 - stem, bar_bottom],
        [stem, bar_bottom],
        [stem, 1.0],
    ];

    let mut path = Path::new();
    let n = pts.len();
    let r = 0.06 * monogram_size;
    for i in 0..n {
        let p = [pts[i][0] * monogram_size, pts[i][1] * monogram_size];
        let prev = [
            pts[(i + n - 1) % n][0] * monogram_size,
            pts[(i + n - 1) % n][1] * monogram_size,
        ];
        let next = [
            pts[(i + 1) % n][0] * monogram_size,
            pts[(i + 1) % n][1] * monogram_size,
        ];
        let v1 = [prev[0] - p[0], prev[1] - p[1]];
        let v2 = [next[0] - p[0], next[1] - p[1]];
        let l1 = (v1[0] * v1[0] + v1[1] * v1[1]).sqrt().max(0.001);
        let l2 = (v2[0] * v2[0] + v2[1] * v2[1]).sqrt().max(0.001);
        let rr = r.min(l1 / 2.0).min(l2 / 2.0);
        let start = [p[0] + v1[0] / l1 * rr, p[1] + v1[1] / l1 * rr];
        let end = [p[0] + v2[0] / l2 * rr, p[1] + v2[1] / l2 * rr];
        if i == 0 {
            path = path.move_to(start);
        } else {
            path = path.line_to(start);
        }
        path = path.quad_to(p, end);
    }
    path = path.close();

    let monogram = el()
        .size(monogram_size, monogram_size)
        .offset(0.0, -size * 0.0995)
        .shape(Shape::new().fill_path(&path, Theme::rgb(0.102, 0.086, 0.075)));

    let obi = el()
        .pin(Some(0.0), None, Some(0.0), Some(0.0))
        .h(obi_height)
        .linear_gradient(
            std::f32::consts::FRAC_PI_4 * 3.0,
            [
                (0.0, Theme::rgb(0.973, 0.392, 0.251)),
                (0.5, Theme::rgb(0.886, 0.271, 0.157)),
                (1.0, Theme::ACCENT_OBI_DARK),
            ],
        )
        .shadow(
            -(size * 0.004),
            size * 0.04,
            Theme::rgba(0.0, 0.0, 0.0, 0.18),
        )
        .child(
            el().pin(Some(0.0), Some(0.0), Some(0.0), None)
                .h((size * 0.004).max(0.5))
                .fill(Theme::rgba(0.0, 0.0, 0.0, 0.16)),
        );

    el().size(size, size)
        .radius(corner_radius)
        .clip_rounded(corner_radius)
        .linear_gradient(
            std::f32::consts::FRAC_PI_4 * 3.0,
            [
                (0.0, Theme::rgb(1.000, 0.992, 0.969)),
                (0.30, Theme::rgb(0.984, 0.961, 0.910)),
                (0.66, Theme::rgb(0.957, 0.918, 0.839)),
                (1.0, Theme::rgb(0.902, 0.835, 0.722)),
            ],
        )
        .border((size * 0.005).max(0.5), Theme::rgba(1.0, 1.0, 1.0, 0.22))
        .shadow(size * 0.04, size * 0.20, Theme::rgba(0.0, 0.0, 0.0, 0.35))
        .shadow(size * 0.10, size * 0.56, Theme::ACCENT.alpha(0.22))
        .child(
            el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                .radial_gradient(
                    [0.0, 0.0],
                    size * 0.9,
                    [
                        (0.0, Theme::rgba(1.0, 1.0, 1.0, 0.55)),
                        (1.0, Color::TRANSPARENT),
                    ],
                ),
        )
        .child(obi)
        .child(el().w_full().h_full().center().child(monogram))
}

pub fn wordmark() -> El {
    text("KOMAFOLD")
        .font(Theme::rounded_font(12.0, 700.0).tracking(3.2))
        .color(Theme::TEXT_PRIMARY)
}

pub fn sidebar_toggle_button(is_collapsed: bool) -> El {
    let help_text = if is_collapsed {
        t(LocKey::ShowSidebarHelp)
    } else {
        t(LocKey::HideSidebarHelp)
    };
    el().key("sidebar-toggle")
        .role("button")
        .label(help_text)
        .help(help_text)
        .focusable(true)
        .cursor(Cursor::Pointer)
        .size(30.0, 30.0)
        .radius(15.0)
        .center()
        .fill(Theme::rgba(1.0, 1.0, 1.0, 0.055))
        .hover(Theme::rgba(1.0, 1.0, 1.0, 0.08))
        .press(Theme::rgba(1.0, 1.0, 1.0, 0.14))
        .border(1.0, Theme::STROKE)
        .on_press(|s: &mut AppState| s.toggle_sidebar())
        .child(
            icon(&icons::SIDEBAR_LEFT, 13.0)
                .color(Theme::TEXT_SECONDARY)
                .a11y_hidden(),
        )
}

pub fn status_badge(status: ReadingStatus) -> El {
    let (label, fg) = match status {
        ReadingStatus::Unread => (t(LocKey::StatusUnread), Theme::TEXT_SECONDARY),
        ReadingStatus::Reading => (t(LocKey::StatusReading), Theme::ACCENT_SOFT),
        ReadingStatus::Completed => (t(LocKey::StatusCompleted), Theme::MINT),
    };
    el().px(7.0)
        .py(4.0)
        .radius(999.0)
        .fill(Theme::rgba(0.0, 0.0, 0.0, 0.58))
        .border(1.0, fg.alpha(0.38))
        .child(
            text(label)
                .font(Theme::rounded_font(9.0, 700.0).tracking(0.7))
                .color(fg),
        )
}

pub fn progress_track(fraction: f64, width: Option<f32>, height: f32) -> El {
    let clamped = fraction.clamp(0.0, 1.0) as f32;
    let mut track = el()
        .h(height)
        .radius(height / 2.0)
        .clip_rounded(height / 2.0)
        .fill(Theme::rgba(1.0, 1.0, 1.0, 0.10));
    if let Some(w) = width {
        track = track.w(w);
    } else {
        track = track.w_full();
    }
    track.child(
        el().h_full()
            .w_frac(clamped)
            .radius(height / 2.0)
            .linear_gradient(
                std::f32::consts::FRAC_PI_2,
                [(0.0, Theme::ACCENT_SOFT), (1.0, Theme::ACCENT)],
            ),
    )
}

pub fn thumbnail_image(
    source: Option<&PageSource>,
    max_pixel: u32,
    fit: SurfaceFit,
    radius: f32,
    fallback_title: Option<&str>,
) -> El {
    let mut box_el = el()
        .w_full()
        .h_full()
        .fill(Theme::PANEL)
        .clip_rounded(radius);

    let fallback = || match fallback_title {
        Some(title) => title_placeholder(title),
        None => placeholder_icon(&icons::BOOK_CLOSED),
    };

    let Some(src) = source else {
        return box_el.child(fallback());
    };

    let (pixels, state) = ThumbnailProvider::shared().request(src, max_pixel);
    match state {
        ThumbnailState::Ready(_) => {
            box_el = box_el.child(el().w_full().h_full().pixels_fit(&pixels, fit));
        }
        ThumbnailState::Failed => {
            box_el = box_el.child(match fallback_title {
                Some(title) => title_placeholder(title),
                None => placeholder_icon(&icons::TRIANGLE_WARN),
            });
        }
        ThumbnailState::Loading => {
            box_el = box_el.child(fallback());
        }
    }
    box_el
}

fn placeholder_icon(ic: &'static Icon) -> El {
    el().w_full()
        .h_full()
        .center()
        .gradient(Theme::PANEL_STRONG, Theme::PANEL)
        .child(icon(ic, 22.0).color(Theme::TEXT_TERTIARY.alpha(0.5)))
}

pub fn title_placeholder(title: &str) -> El {
    let hue = Theme::hue_for(title);
    let c1 = Theme::hsv(hue, 0.42, 0.30);
    let c2 = Theme::hsv((hue + 0.06) % 1.0, 0.50, 0.14);
    el().w_full()
        .h_full()
        .center()
        .linear_gradient(std::f32::consts::FRAC_PI_4 * 3.0, [(0.0, c1), (1.0, c2)])
        .child(icon(&icons::BOOK_CLOSED, 26.0).color(Theme::rgba(1.0, 1.0, 1.0, 0.55)))
}

pub fn secondary_button(
    key: &'static str,
    label: &str,
    on_press: impl Fn(&mut AppState, &mut Tx) + 'static,
) -> El {
    el().key(key)
        .role("button")
        .label(label)
        .focusable(true)
        .cursor(Cursor::Pointer)
        .px(14.0)
        .py(8.0)
        .radius(999.0)
        .press_scale(0.97)
        .press_motion(
            Curve::tween(0.08, Easing::EASE_OUT),
            Curve::tween(0.14, Easing::EASE_OUT),
        )
        .fill(Theme::rgba(1.0, 1.0, 1.0, 0.06))
        .hover(Theme::rgba(1.0, 1.0, 1.0, 0.05))
        .press(Theme::rgba(1.0, 1.0, 1.0, 0.11))
        .border(1.0, Theme::STROKE)
        .on_press_tx(on_press)
        .child(
            text(label)
                .font(Theme::ui_font(12.0, 600.0))
                .color(Theme::TEXT_SECONDARY)
                .a11y_hidden(),
        )
}

/// Komafold's custom traffic light window controls, aligned with the SwiftUI
/// `WindowTrafficLights` component at (30, 26) in the sidebar & welcome view.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub fn window_traffic_lights(is_full_screen: bool) -> El {
    let close_color = Theme::rgb(1.00, 0.37, 0.34);
    let minimize_color = Theme::rgb(1.00, 0.74, 0.18);
    let zoom_color = Theme::rgb(0.16, 0.78, 0.25);

    let close_btn = traffic_light_button(
        "tl-close",
        close_color,
        &icons::CLOSE,
        t(LocKey::CloseWindow),
        false,
        |_, tx| tx.close_window(),
    );

    let min_btn = traffic_light_button(
        "tl-minimize",
        minimize_color,
        &icons::MINUS,
        t(LocKey::MinimizeWindow),
        is_full_screen,
        |_, tx| tx.minimize(),
    );

    let zoom_icon = if is_full_screen {
        &icons::SHRINK_DIAGONAL
    } else {
        &icons::EXPAND_DIAGONAL
    };
    let zoom_help = if is_full_screen {
        t(LocKey::ExitFullScreenHelp)
    } else {
        t(LocKey::FullScreenHelp)
    };
    let zoom_btn = traffic_light_button(
        "tl-zoom",
        zoom_color,
        zoom_icon,
        zoom_help,
        false,
        move |_, tx| tx.set_full_screen(!is_full_screen),
    );

    row()
        .key("window-traffic-lights")
        .gap(8.0)
        .items_center()
        .child(close_btn)
        .child(min_btn)
        .child(zoom_btn)
}

#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
fn traffic_light_button(
    key: &'static str,
    color: Color,
    sym: &'static Icon,
    help_text: &str,
    disabled: bool,
    on_press: impl Fn(&mut AppState, &mut Tx) + 'static,
) -> El {
    let mut btn = el()
        .key(key)
        .role("button")
        .label(help_text)
        .help(help_text)
        .size(12.0, 12.0)
        .radius(6.0)
        .center()
        .fill(color)
        .border(0.5, Theme::rgba(0.0, 0.0, 0.0, 0.12))
        .opacity(if disabled { 0.35 } else { 1.0 })
        .disabled(disabled)
        .child(
            icon(sym, 6.5)
                .color(Theme::rgba(0.0, 0.0, 0.0, 0.55))
                .opacity(0.0)
                .a11y_hidden(),
        );
    if !disabled {
        btn = btn
            .hover(Theme::rgba(0.0, 0.0, 0.0, 0.08))
            .press(Theme::rgba(0.0, 0.0, 0.0, 0.18))
            .on_press_tx(on_press);
    }
    btn
}
