//! Startup splash: shows real local model loading progress and status.

use crate::{
    state::{GlobalUiState, UiState},
    ui::{native_close, theme, window_manager},
};
use gpui_kit::*;
use gpui_kit_assets::IconName;

const TITLE: &str = "Capmate Splash";
const WIDTH: f32 = 360.;
const HEIGHT: f32 = 196.;

pub fn open(cx: &mut App) {
    let bounds = window_manager::centered_bounds(cx, WIDTH, HEIGHT, false);
    let options = WindowOptions {
        kind: WindowKind::PopUp,
        window_background: WindowBackgroundAppearance::Transparent,
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        titlebar: Some(TitlebarOptions {
            title: Some(TITLE.into()),
            appears_transparent: true,
            traffic_light_position: None,
        }),
        #[cfg(target_os = "linux")]
        window_decorations: Some(WindowDecorations::Client),
        focus: false,
        show: true,
        is_resizable: false,
        is_movable: false,
        is_minimizable: false,
        ..Default::default()
    };
    cx.open_window(options, |_, cx| cx.new(Splash::new))
        .detach_and_log_err(cx);
}

pub fn close(cx: &mut App) {
    cx.defer(|_| native_close::close_window_by_title(TITLE));
}

struct Splash {
    state: Entity<UiState>,
}

impl Splash {
    fn new(cx: &mut Context<Self>) -> Self {
        let state = cx.global::<GlobalUiState>().0.clone();
        cx.observe(&state, |_, _, cx| cx.notify()).detach();
        Self { state }
    }
}

impl Render for Splash {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        #[cfg(target_os = "macos")]
        window.set_native_titlebar_visibility(false);
        #[cfg(not(target_os = "macos"))]
        let _ = window;

        let state = self.state.read(cx).clone();
        let progress = state.loading_progress.clamp(0.0, 1.0);
        let percent = (progress * 100.0).round() as u32;

        div()
            .size_full()
            .flex()
            .flex_col()
            .justify_center()
            .p(px(24.))
            .rounded(px(18.))
            .bg(rgb(theme::SURFACE))
            .border_1()
            .border_color(rgb(theme::BORDER))
            .gap_3()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .child(
                        div()
                            .w(px(38.))
                            .h(px(38.))
                            .rounded(px(11.))
                            .bg(rgb(theme::ACCENT_SOFT))
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_size(px(20.))
                            .text_color(rgb(theme::ACCENT))
                            .child(IconName::AudioWaveform),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_0p5()
                            .child(
                                div()
                                    .text_base()
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(rgb(theme::TEXT))
                                    .child("Capmate"),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(rgb(theme::MUTED))
                                    .child("完全离线 · 本地实时字幕"),
                            ),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(rgb(theme::TEXT_SUB))
                                    .child(state.loading_status.clone()),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(rgb(theme::CYAN))
                                    .child(format!("{percent}%")),
                            ),
                    )
                    .child(
                        div()
                            .h(px(6.))
                            .w_full()
                            .rounded_full()
                            .bg(rgb(theme::SURFACE_ALT))
                            .child(
                                div()
                                    .h_full()
                                    .w(px((WIDTH - 48.0) * progress))
                                    .rounded_full()
                                    .bg(rgb(if state.model_error.is_some() {
                                        theme::RECORD
                                    } else {
                                        theme::ACCENT
                                    })),
                            ),
                    ),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(rgb(theme::MUTED))
                    .child("正在加载内置 Qwen3-ASR-1.7B 与 Silero VAD，无需联网"),
            )
    }
}
