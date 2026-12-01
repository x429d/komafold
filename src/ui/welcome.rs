use crate::core::localization::{LocKey, t};
use crate::state::AppState;
use crate::ui::theme::{
    Theme, icons, logo_mark, secondary_button, window_traffic_lights, wordmark,
};
use rune::{
    Align, Color, Cursor, Curve, Cx, Easing, El, Spring, SpringPair, Transition, col, el, icon,
    row, spacer, text,
};

const FORMAT_BADGES: &[&str] = &[
    "CBZ", "CBR", "PDF", "WebP", "PNG", "JPEG", "AVIF", "HEIC", "JXL",
];

pub fn welcome_view(s: &AppState, cx: &Cx<AppState>, overlay_layer: &mut Vec<El>) -> El {
    let is_full_screen = cx.is_full_screen();
    let insets = cx.chrome_insets();
    let header_h = if cfg!(target_os = "macos") {
        52.0
    } else {
        insets.height.max(44.0)
    };
    let mut header = row()
        .key("welcome-header")
        .w_full()
        .h(header_h)
        .items_center()
        .pr(20.0 + insets.trailing)
        .window_drag();
    if cfg!(target_os = "macos") && !is_full_screen {
        header = header.child(el().pl(30.0).child(window_traffic_lights(false)));
    } else if insets.leading > 0.0 {
        header = header.child(el().w(insets.leading));
    }
    header = header.child(spacer());

    let content = col()
        .key("welcome-card")
        .max_w(490.0)
        .items_center()
        .gap(20.0)
        .child(logo_mark(78.0))
        .child(
            col()
                .items_center()
                .gap(8.0)
                .child(
                    text("KOMAFOLD")
                        .font(Theme::rounded_font(20.0, 700.0).tracking(6.0))
                        .color(Theme::TEXT_PRIMARY),
                )
                .child(
                    text(t(LocKey::WelcomeTagline))
                        .font(Theme::serif_font(15.0, 400.0).italic())
                        .color(Theme::TEXT_SECONDARY)
                        .align(Align::Center),
                )
                .child(
                    text(t(LocKey::WelcomeDescription))
                        .font(Theme::ui_font(13.0, 400.0).lh(19.0))
                        .color(Theme::TEXT_TERTIARY)
                        .align(Align::Center)
                        .wrap(),
                ),
        )
        .child(primary_add_button())
        .child(format_badges_row())
        .child(structure_explainer(s))
        .child(
            text(t(LocKey::WelcomeFooter))
                .font(Theme::ui_font(11.0, 400.0))
                .color(Theme::TEXT_TERTIARY)
                .align(Align::Center)
                .wrap(),
        );

    let drop_area = col()
        .key("welcome-root")
        .w_full()
        .h_full()
        .fill(Theme::BACKGROUND)
        .on_drop_files(|s: &mut AppState, paths, _tx| {
            s.add_collections(paths);
        })
        .child(
            el().pin(Some(0.0), Some(0.0), Some(0.0), None)
                .h(420.0)
                .radial_gradient(
                    [0.5, 0.25],
                    420.0,
                    [(0.0, Theme::ACCENT.alpha(0.11)), (1.0, Color::TRANSPARENT)],
                ),
        )
        .child(header)
        .child(
            el().grow(1.0)
                .w_full()
                .center()
                .px(32.0)
                .pb(32.0)
                .child(content),
        );

    let _ = overlay_layer;
    drop_area
}

fn primary_add_button() -> El {
    el().key("welcome-add-collection")
        .role("button")
        .label(t(LocKey::AddCollection))
        .focusable(true)
        .cursor(Cursor::Pointer)
        .px(20.0)
        .py(10.0)
        .radius(999.0)
        .press_scale(0.97)
        .press_motion(
            Curve::tween(0.08, Easing::EASE_OUT),
            Curve::tween(0.14, Easing::EASE_OUT),
        )
        .fill(Theme::ACCENT)
        .hover(Theme::rgba(1.0, 1.0, 1.0, 0.08))
        .press(Theme::rgba(0.0, 0.0, 0.0, 0.14))
        .shadow(6.0, 18.0, Theme::ACCENT.alpha(0.28))
        .on_press_tx(|s: &mut AppState, tx| s.prompt_add_collection(tx))
        .child(
            row()
                .gap(8.0)
                .items_center()
                .a11y_hidden()
                .child(icon(&icons::FOLDER_PLUS, 14.0).color(Color::WHITE))
                .child(
                    text(t(LocKey::AddCollection))
                        .font(Theme::ui_font(13.0, 600.0))
                        .color(Color::WHITE),
                ),
        )
}

fn format_badges_row() -> El {
    let mut r = row().key("format-badges").gap(6.0).wrap().center();
    for fmt in FORMAT_BADGES {
        r = r.child(
            el().px(7.0)
                .py(3.0)
                .radius(6.0)
                .fill(Theme::PANEL)
                .border(1.0, Theme::STROKE)
                .child(
                    text(*fmt)
                        .font(Theme::mono_font(10.5, 500.0))
                        .color(Theme::TEXT_TERTIARY),
                ),
        );
    }
    r
}

fn structure_explainer(s: &AppState) -> El {
    let toggle = el()
        .key("structure-toggle")
        .role("button")
        .label(t(LocKey::WelcomeHowItWorks))
        .focusable(true)
        .cursor(Cursor::Pointer)
        .px(10.0)
        .py(5.0)
        .radius(7.0)
        .hover(Theme::rgba(1.0, 1.0, 1.0, 0.05))
        .on_press(|s: &mut AppState| s.show_structure = !s.show_structure)
        .child(
            row()
                .gap(6.0)
                .items_center()
                .a11y_hidden()
                .child(
                    text(t(LocKey::WelcomeHowItWorks))
                        .font(Theme::ui_font(12.0, 500.0))
                        .color(Theme::TEXT_SECONDARY),
                )
                .child(
                    icon(
                        if s.show_structure {
                            &icons::CHEVRON_DOWN
                        } else {
                            &icons::CHEVRON_RIGHT
                        },
                        11.0,
                    )
                    .color(Theme::TEXT_TERTIARY),
                ),
        );

    let mut wrapper = col()
        .w_full()
        .items_center()
        .gap(10.0)
        .animate_layout()
        .child(toggle);
    if s.show_structure {
        let tree_text = format!(
            "{}  ({})\n├── {} /\n│   ├── {} /\n│   │   └── {}\n│   └── Vol 02.cbz / .cbr / .pdf\n└── Standalone.cbz",
            t(LocKey::StructureCollection),
            t(LocKey::StructureAnyFolder),
            t(LocKey::StructureManga),
            t(LocKey::StructureChapter),
            t(LocKey::StructureImagesOrSubfolders),
        );
        wrapper = wrapper.child(
            col()
                .key("structure-card")
                .w_full()
                .padding(14.0)
                .radius(12.0)
                .fill(Theme::PANEL)
                .border(1.0, Theme::STROKE)
                .gap(8.0)
                .transition(
                    Transition::offset(0.0, -8.0)
                        .combined(Transition::scale(0.98))
                        .combined(Transition::opacity())
                        .springs(SpringPair::new(Theme::SPRING, Spring::smooth(0.18, 0.0))),
                )
                .child(
                    text(tree_text)
                        .font(Theme::mono_font(11.0, 400.0).lh(17.5))
                        .color(Theme::TEXT_SECONDARY)
                        .wrap(),
                ),
        );
    }
    wrapper
}

pub fn about_modal(s: &AppState) -> Option<El> {
    if !s.about_open {
        return None;
    }
    let version = env!("CARGO_PKG_VERSION");
    let card = col()
        .key("about-card")
        .w(340.0)
        .padding(24.0)
        .radius(16.0)
        .fill(Theme::PANEL_STRONG)
        .border(1.0, Theme::STROKE_STRONG)
        .shadow(18.0, 44.0, Theme::rgba(0.0, 0.0, 0.0, 0.65))
        .transition(
            Transition::scale(0.96)
                .combined(Transition::opacity())
                .springs(SpringPair::new(
                    Spring::smooth(0.18, 0.0),
                    Spring::smooth(0.14, 0.0),
                )),
        )
        .modal_tx(true, |s: &mut AppState, _tx| s.about_open = false)
        .items_center()
        .gap(14.0)
        .child(logo_mark(64.0))
        .child(wordmark())
        .child(
            text(format!("v{version}"))
                .font(Theme::mono_font(11.5, 500.0))
                .color(Theme::TEXT_SECONDARY),
        )
        .child(
            text(t(LocKey::WelcomeTagline))
                .font(Theme::serif_font(13.5, 400.0).italic())
                .color(Theme::TEXT_SECONDARY)
                .align(Align::Center)
                .wrap(),
        )
        .child(
            el().pt(4.0)
                .child(secondary_button("about-close", t(LocKey::Ok), |s, _tx| {
                    s.about_open = false
                })),
        );

    Some(
        el().key("about-backdrop")
            .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
            .fill(Theme::rgba(0.0, 0.0, 0.0, 0.52))
            .transition(Transition::opacity().springs(SpringPair::new(
                Spring::smooth(0.14, 0.0),
                Spring::smooth(0.12, 0.0),
            )))
            .center()
            .child(card),
    )
}

pub fn error_modal(s: &AppState) -> Option<El> {
    let message = s.error_message.as_ref()?;
    let card = col()
        .key("error-card")
        .w(380.0)
        .padding(22.0)
        .radius(16.0)
        .fill(Theme::PANEL_STRONG)
        .border(1.0, Theme::STROKE_STRONG)
        .shadow(18.0, 44.0, Theme::rgba(0.0, 0.0, 0.0, 0.65))
        .transition(
            Transition::scale(0.96)
                .combined(Transition::opacity())
                .springs(SpringPair::new(
                    Spring::smooth(0.18, 0.0),
                    Spring::smooth(0.14, 0.0),
                )),
        )
        .modal_tx(true, |s: &mut AppState, _tx| s.error_message = None)
        .gap(14.0)
        .child(
            row()
                .gap(10.0)
                .items_center()
                .child(icon(&icons::TRIANGLE_WARN, 18.0).color(Theme::ACCENT))
                .child(
                    text(t(LocKey::ErrorTitle))
                        .font(Theme::ui_font(15.0, 700.0))
                        .color(Theme::TEXT_PRIMARY),
                ),
        )
        .child(
            text(message.clone())
                .font(Theme::ui_font(13.0, 400.0).lh(19.0))
                .color(Theme::TEXT_SECONDARY)
                .wrap(),
        )
        .child(row().w_full().child(spacer()).child(secondary_button(
            "error-ok",
            t(LocKey::Ok),
            |s, _tx| s.error_message = None,
        )));

    Some(
        el().key("error-backdrop")
            .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
            .fill(Theme::rgba(0.0, 0.0, 0.0, 0.52))
            .transition(Transition::opacity().springs(SpringPair::new(
                Spring::smooth(0.14, 0.0),
                Spring::smooth(0.12, 0.0),
            )))
            .center()
            .child(card),
    )
}
