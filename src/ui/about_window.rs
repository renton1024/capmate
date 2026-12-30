//! About window with version, bundled runtime details, license, and logo.

use crate::{
    settings,
    ui::{components, theme},
};
use gpui_kit::{component::button::Button, *};
use gpui_kit_assets::IconName;

static ABOUT_OPEN: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub fn open(cx: &mut App) {
    use std::sync::atomic::Ordering;
    if ABOUT_OPEN.swap(true, Ordering::SeqCst) {
        return;
    }
    let bounds = centered_bounds(cx, px(460.), px(560.));
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        titlebar: Some(TitlebarOptions {
            title: Some("关于 Capmate".into()),
            ..Default::default()
        }),
        is_resizable: false,
        ..Default::default()
    };
    gpui_kit::open_window(options, cx, |_, cx| cx.new(|_| AboutWindow)).detach_and_log_err(cx);
}

pub fn centered_bounds(cx: &App, width: Pixels, height: Pixels) -> Bounds<Pixels> {
    if let Some(display) = cx.primary_display() {
        let d = display.visible_bounds();
        let w = width.min(d.size.width - px(40.));
        let h = height.min(d.size.height - px(40.));
        Bounds {
            origin: point(
                d.origin.x + (d.size.width - w) / 2.0,
                d.origin.y + (d.size.height - h) / 2.0,
            ),
            size: size(w, h),
        }
    } else {
        Bounds {
            origin: point(px(120.), px(100.)),
            size: size(width, height),
        }
    }
}

/// Shared content used by both the About window and the About settings tab.
pub fn about_content() -> Div {
    div()
        .flex()
        .flex_col()
        .items_center()
        .gap_3()
        .py_3()
        // A fixed-size brand badge: GPUI's inline SVG and disk-backed img
        // elements both fail to render reliably in this window and previously
        // caused the layout to overflow.
        .child(
            div()
                .w(px(84.))
                .h(px(84.))
                .flex_shrink_0()
                .rounded(px(20.))
                .bg(rgb(theme::ACCENT))
                .flex()
                .items_center()
                .justify_center()
                .text_size(px(42.))
                .text_color(rgb(0xFFFFFF))
                .child(gpui_kit_assets::IconName::AudioWaveform),
        )
        .child(
            div()
                .flex_shrink_0()
                .text_xl()
                .font_weight(FontWeight::BOLD)
                .child("Capmate"),
        )
        .child(
            components::pill(
                format!("版本 {}", settings::APP_VERSION),
                theme::CYAN,
                theme::SURFACE_ALT,
            )
            .flex_shrink_0(),
        )
        .child(
            div()
                .flex_shrink_0()
                .text_sm()
                .text_color(rgb(theme::TEXT_SUB))
                .child("完全离线 · 本地实时字幕与录制工具"),
        )
        // Flat rows with explicit heights: GPUI mis-measures nested flex_col
        // card heights, which previously clipped the card and overlapped the
        // remaining rows with the footer text.
        .child(
            div()
                .w_full()
                .px_4()
                .py_2()
                .flex_shrink_0()
                .rounded(px(theme::RADIUS))
                .bg(rgb(theme::SURFACE))
                .border_1()
                .border_color(rgb(theme::BORDER))
                .flex()
                .flex_col()
                .gap_2()
                .child(info_row("本地模型", "Whisper-large-v3-turbo (q5_0)"))
                .child(info_row("字幕引擎", "流式窗口 + LocalAgreement-2"))
                .child(info_row("音视频封装", "内置 FFmpeg · libx264 / AAC"))
                .child(info_row("界面框架", "Rust · GPUI / gpui-kit"))
                .child(info_row("开源许可", "MIT License")),
        )
        .child(
            div()
                .flex_shrink_0()
                .text_xs()
                .text_color(rgb(theme::MUTED))
                .child("无需联网 · 音频与文字仅保存在本机"),
        )
}

fn info_row(label: &'static str, value: &'static str) -> Div {
    div()
        .flex()
        .flex_shrink_0()
        .h(px(22.))
        .items_center()
        .justify_between()
        .gap_2()
        .child(div().text_xs().text_color(rgb(theme::MUTED)).child(label))
        .child(
            div()
                .text_xs()
                .text_color(rgb(theme::TEXT_SUB))
                .child(value),
        )
}

struct AboutWindow;

impl Drop for AboutWindow {
    fn drop(&mut self) {
        ABOUT_OPEN.store(false, std::sync::atomic::Ordering::SeqCst);
    }
}

impl Render for AboutWindow {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .bg(rgb(theme::CANVAS))
            .text_color(rgb(theme::TEXT))
            .p(px(16.))
            .flex()
            .flex_col()
            .gap_2()
            .child(div().flex_1().child(about_content()))
            .child(
                div().flex().justify_end().child(
                    Button::new("about-close")
                        .icon(IconName::Check)
                        .label("关闭")
                        .on_click(|_, window, _| window.remove_window()),
                ),
            )
    }
}
