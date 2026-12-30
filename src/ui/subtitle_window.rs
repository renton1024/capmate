//! Always-on-top transparent subtitle overlay with card / borderless styles.

use crate::{
    settings::SubtitleStyle,
    state::{GlobalUiState, UiState},
    ui::{SessionHandle, drag, theme},
};
use gpui_kit::*;
use gpui_kit_assets::IconName;

pub fn open(cx: &mut App, _handle: SessionHandle) {
    let bounds = subtitle_bounds(cx);
    let options = WindowOptions {
        kind: WindowKind::PopUp,
        window_background: WindowBackgroundAppearance::Transparent,
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        titlebar: None,
        focus: false,
        show: true,
        is_resizable: false,
        is_movable: true,
        is_minimizable: false,
        ..Default::default()
    };
    // Open a plain GPUI window rather than gpui_kit::open_window. The latter
    // mounts gpui_component's Root plugin, which forces an opaque theme
    // background and window border onto every window, turning the overlay into
    // a solid black bar.
    cx.open_window(options, |_, cx| cx.new(SubtitleOverlay::new))
        .detach_and_log_err(cx);
}

fn subtitle_bounds(cx: &App) -> Bounds<Pixels> {
    let width = px(960.);
    let height = px(170.);
    if let Some(display) = cx.primary_display() {
        let d = display.visible_bounds();
        let w = width.min(d.size.width - px(80.));
        let x = d.origin.x + (d.size.width - w) / 2.0;
        let y = d.origin.y + d.size.height - height - px(32.);
        Bounds {
            origin: point(x, y),
            size: size(w, height),
        }
    } else {
        Bounds {
            origin: point(px(100.), px(100.)),
            size: size(width, height),
        }
    }
}

struct SubtitleOverlay {
    state: Entity<UiState>,
}

impl SubtitleOverlay {
    fn new(cx: &mut Context<Self>) -> Self {
        let state = cx.global::<GlobalUiState>().0.clone();
        cx.observe(&state, |_, _, cx| cx.notify()).detach();
        Self { state }
    }
}

impl Render for SubtitleOverlay {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let state = self.state.read(cx).clone();
        let text = state.subtitle.trim();
        if !state.subtitle_visible || text.is_empty() {
            return div().size_full();
        }
        let content = match state.settings.subtitle_style {
            // Only the opaque card style is draggable; transparent mode stays
            // click-through friendly with no drag handle.
            SubtitleStyle::Card => drag::draggable(card_style(&state, text)),
            SubtitleStyle::Transparent => transparent_style(&state, text),
        };
        div()
            .size_full()
            .flex()
            .items_end()
            .justify_center()
            .pb_6()
            .child(content)
    }
}

fn card_style(state: &UiState, text: &str) -> Div {
    div()
        .max_w(px(880.))
        .px_6()
        .py_3()
        .rounded(px(18.))
        .bg(rgba(theme::OVERLAY_BG))
        .border_1()
        .border_color(rgba(theme::OVERLAY_BORDER))
        .flex()
        .flex_col()
        .gap_1()
        .cursor_grab()
        .child(
            div()
                .flex()
                .items_center()
                .gap_1_5()
                .text_xs()
                .text_color(rgb(theme::CYAN))
                .child(IconName::Captions)
                .child("实时字幕"),
        )
        .child(
            div()
                .text_size(px(state.subtitle_font_size))
                .font_weight(FontWeight::MEDIUM)
                .text_color(rgb(theme::TEXT))
                .child(text.to_string()),
        )
}

fn transparent_style(state: &UiState, text: &str) -> Div {
    // No card, no border, no background, no shadow: the overlay window is
    // completely transparent and only the subtitle glyphs are painted.
    div()
        .max_w(px(900.))
        .px_3()
        .py_1()
        .text_size(px(state.subtitle_font_size))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(rgb(0xFFFFFF))
        .child(text.to_string())
}
