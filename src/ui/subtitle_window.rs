//! Always-on-top text-only subtitle overlay. No card, no background, no border:
//! only the subtitle glyphs are painted. Drag the text itself to move it.

use crate::{
    state::{GlobalUiState, UiState},
    ui::{SessionHandle, drag, native_close, theme},
};
use gpui_kit::*;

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
        app_owns_titlebar_drag: true,
        ..Default::default()
    };
    // Plain GPUI window: gpui_kit::open_window mounts gpui_component's Root
    // plugin, which forces an opaque theme background onto every window.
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
    shadow_disabled: bool,
}

impl SubtitleOverlay {
    fn new(cx: &mut Context<Self>) -> Self {
        let state = cx.global::<GlobalUiState>().0.clone();
        cx.observe(&state, |_, _, cx| cx.notify()).detach();
        Self {
            state,
            shadow_disabled: false,
        }
    }
}

impl Render for SubtitleOverlay {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // The native NSWindow exists by the first render. Remove its shadow
        // once so the overlay is literally just floating text, no rectangle.
        if !self.shadow_disabled {
            self.shadow_disabled = true;
            native_close::disable_shadow_for_untitled();
        }
        let state = self.state.read(cx).clone();
        let text = state.subtitle.trim();
        if !state.subtitle_visible || text.is_empty() {
            return div().size_full();
        }
        div()
            .size_full()
            .flex()
            .items_end()
            .justify_center()
            .pb_6()
            // Dragging the text itself moves the always-on-top overlay.
            .child(drag::draggable(subtitle_lines(&state)))
    }
}

/// Text only: no background, no border, no shadow, no padding. Reserve two
/// lines of height so short sentences never make the text jump vertically.
fn subtitle_lines(state: &UiState) -> Div {
    let mut lines = div()
        .w_full()
        .flex()
        .flex_col()
        .gap_1()
        .min_h(px(state.subtitle_font_size * 2.6))
        .justify_end()
        .cursor_grab();
    for line in state.subtitle.lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        lines = lines.child(
            div()
                .text_size(px(state.subtitle_font_size))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(rgb(theme::TEXT))
                .child(line.to_string()),
        );
    }
    lines
}
