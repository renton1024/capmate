//! Minimal main control window: one primary action, two small source pickers,
//! and a collapsible transcript history. The window height follows its content.

use crate::{
    capture::sources,
    session::Session,
    state::{GlobalUiState, Phase, UiState},
    ui::{
        SessionHandle, components, menus, settings_window, theme, transcript_panel, window_manager,
    },
};
use gpui_kit::{AnyWindowHandle, component::button::Button, prelude::*, size, *};
use gpui_kit_assets::IconName;

const HEADER_H: f32 = 34.;
const CONTROLS_H: f32 = 50.;
const BANNER_H: f32 = 32.;
const PAD: f32 = 10.;
const GAP: f32 = 8.;

pub struct MainWindow {
    session: Session,
    state: Entity<UiState>,
    window_handle: Option<AnyWindowHandle>,
    layout_flags: Option<(bool, f32)>,
}

impl MainWindow {
    pub fn new(handle: SessionHandle, cx: &mut Context<Self>) -> Self {
        let state = cx.global::<GlobalUiState>().0.clone();
        cx.observe(
            &state,
            |this: &mut Self, entity: Entity<UiState>, cx: &mut Context<Self>| {
                let s = entity.read(cx);
                let expanded = !s.transcript_collapsed;
                let banner_h = s
                    .error
                    .as_deref()
                    .map(|err| banner_height(&display_error(err)))
                    .unwrap_or(0.0)
                    + s.notice.as_deref().map(banner_height).unwrap_or(0.0);
                let flags = (expanded, banner_h);
                if this.layout_flags != Some(flags) {
                    this.layout_flags = Some(flags);
                    if let Some(handle) = this.window_handle {
                        let height = content_height(expanded, banner_h);
                        let _ = handle.update(cx, |_, window, _| {
                            window.resize(size(px(window_manager::MAIN_WIDTH), px(height)));
                        });
                    }
                }
                cx.notify();
            },
        )
        .detach();
        Self {
            session: handle.0,
            state,
            window_handle: None,
            layout_flags: None,
        }
    }
}

/// Exact content height for the visible panels so collapsing the transcript
/// immediately shrinks the native window.
pub(crate) fn content_height(expanded: bool, banner_h: f32) -> f32 {
    let mut h = PAD * 2.0 + HEADER_H + GAP + CONTROLS_H + GAP;
    h += transcript_panel::height(expanded);
    if banner_h > 0.0 {
        h += banner_h;
    }
    h
}

fn display_error(err: &str) -> String {
    if err == sources::PERMISSION_HINT {
        "屏幕录制权限未生效 · 点击「录屏」查看授权指引".to_string()
    } else {
        err.to_string()
    }
}

/// Banner height grows with wrapped text so long guidance is never clipped.
fn banner_height(text: &str) -> f32 {
    let lines = (text.chars().count() / 28 + 1).clamp(1, 3);
    BANNER_H + (lines - 1) as f32 * 16.0 + GAP
}

impl Render for MainWindow {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.window_handle.is_none() {
            self.window_handle = Some(window.window_handle());
        }
        let state = self.state.read(cx).clone();
        let recording = state.phase != Phase::Idle;
        let bounds = window.window_bounds();

        div()
            .size_full()
            .bg(rgb(theme::CANVAS))
            .text_color(rgb(theme::TEXT))
            .p(px(PAD))
            .flex()
            .flex_col()
            .gap(px(GAP))
            .child(header(&self.session, &state))
            .child(controls(&self.session, &state, recording, bounds))
            .when_some(state.error.as_deref().map(display_error), |this, err| {
                this.child(banner(err, theme::RECORD, theme::RECORD_SOFT))
            })
            .when_some(state.notice.clone(), |this, note| {
                this.child(banner(note, theme::CYAN, theme::ACCENT_SOFT))
            })
            .child(transcript_panel::transcript(&self.session, &state))
    }
}

fn banner(text: String, fg: u32, bg: u32) -> Div {
    div()
        .min_h(px(banner_height(&text)))
        .flex_shrink_0()
        .flex()
        .items_center()
        .px_3()
        .py_1()
        .rounded(px(8.))
        .bg(rgb(bg))
        .text_xs()
        .text_color(rgb(fg))
        .child(div().w_full().child(text))
}

fn header(session: &Session, state: &UiState) -> Div {
    let (dot, label, fg, bg) = if state.loading {
        (theme::ACCENT, "加载模型", theme::ACCENT, theme::ACCENT_SOFT)
    } else {
        match state.phase {
            Phase::Idle => (theme::MUTED, "待命", theme::TEXT_SUB, theme::SURFACE_ALT),
            Phase::Starting => (theme::ACCENT, "启动中", theme::ACCENT, theme::ACCENT_SOFT),
            Phase::Recording => (theme::RECORD, "录制中", theme::RECORD, theme::RECORD_SOFT),
            Phase::Stopping => (theme::WARN, "保存中", theme::WARN, theme::SURFACE_ALT),
        }
    };
    let mini = session.clone();
    let settings = session.clone();
    div()
        .h(px(HEADER_H))
        .flex_shrink_0()
        .flex()
        .items_center()
        .justify_between()
        .gap_2()
        .child(
            div()
                .flex()
                .items_center()
                .gap_2()
                .text_base()
                .font_weight(FontWeight::BOLD)
                .child("Capmate")
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_1_5()
                        .px_2()
                        .py_0p5()
                        .rounded_full()
                        .bg(rgb(bg))
                        .child(div().w(px(6.)).h(px(6.)).rounded_full().bg(rgb(dot)))
                        .child(
                            div()
                                .text_xs()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(rgb(fg))
                                .child(label),
                        ),
                ),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap_1()
                .child(
                    Button::new("minimize-mini")
                        .icon(IconName::PanelTop)
                        .compact()
                        .tooltip("收起到顶部小窗（双击小窗展开）")
                        .on_click(move |_, _, cx| {
                            window_manager::open_mini(cx, mini.clone());
                        }),
                )
                .child(
                    Button::new("open-settings")
                        .icon(IconName::Settings)
                        .compact()
                        .tooltip("设置 (⌘,)")
                        .on_click(move |_, _, cx| {
                            settings_window::open(cx, settings.clone());
                        }),
                ),
        )
}

fn controls(session: &Session, state: &UiState, recording: bool, bounds: WindowBounds) -> Div {
    let toggle = session.clone();
    let audio = session.clone();
    let video = session.clone();
    let audio_mode = state.settings.audio_source;
    let video_active = state.record_video && state.settings.save_video;

    components::card()
        .h(px(CONTROLS_H))
        .p_2()
        .flex_shrink_0()
        .flex()
        .items_center()
        .justify_between()
        .gap_2()
        .child(
            div()
                .id("toggle-session")
                .flex_shrink_0()
                .flex()
                .items_center()
                .gap_2()
                .px(px(14.))
                .py_1p5()
                .rounded(px(9.))
                .bg(rgb(if recording {
                    theme::RECORD_SOFT
                } else {
                    theme::ACCENT
                }))
                .border_1()
                .border_color(rgb(if recording {
                    theme::RECORD
                } else {
                    theme::ACCENT
                }))
                .cursor_pointer()
                .on_click(move |_, _, _| toggle.toggle())
                .child(
                    div()
                        .text_color(rgb(if recording {
                            theme::RECORD
                        } else {
                            theme::TEXT
                        }))
                        .child(if recording {
                            IconName::CircleStop
                        } else {
                            IconName::CirclePlay
                        }),
                )
                .child(
                    div()
                        .text_sm()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(if recording {
                            theme::RECORD
                        } else {
                            theme::TEXT
                        }))
                        .child(if recording { "停止" } else { "开始" }),
                ),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap_1()
                .child(
                    div()
                        .id("audio-source-menu")
                        .flex_shrink_0()
                        .flex()
                        .items_center()
                        .gap_1_5()
                        .px_2p5()
                        .py_1p5()
                        .rounded(px(8.))
                        .bg(rgb(theme::SURFACE_ALT))
                        .cursor_pointer()
                        .on_click(move |_, _, cx| {
                            menus::toggle_audio(cx, audio.clone(), bounds);
                        })
                        .child(
                            div()
                                .text_color(rgb(theme::CYAN))
                                .child(IconName::AudioLines),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(rgb(theme::TEXT_SUB))
                                .child(audio_mode.short_label()),
                        ),
                )
                .child(
                    div()
                        .id("screen-source-menu")
                        .flex_shrink_0()
                        .flex()
                        .items_center()
                        .gap_1_5()
                        .px_2p5()
                        .py_1p5()
                        .rounded(px(8.))
                        .bg(rgb(if video_active {
                            theme::ACCENT_SOFT
                        } else {
                            theme::SURFACE_ALT
                        }))
                        .cursor_pointer()
                        .on_click(move |_, _, cx| {
                            menus::toggle_source(cx, video.clone(), bounds);
                        })
                        .child(
                            div()
                                .text_color(rgb(if video_active {
                                    theme::ACCENT
                                } else {
                                    theme::TEXT_SUB
                                }))
                                .child(IconName::MonitorPlay),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(rgb(if video_active {
                                    theme::TEXT
                                } else {
                                    theme::TEXT_SUB
                                }))
                                .child("录屏"),
                        ),
                ),
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[::core::prelude::v1::test]
    fn banner_height_grows_with_wrapped_text() {
        assert_eq!(banner_height("短提示"), BANNER_H + GAP);
        let long = "系统播放声音采集不可用，当前仅录制另一路声音。请在「系统设置 → 隐私与安全性」中允许 Capmate 访问系统音频。";
        assert!(banner_height(long) > BANNER_H + GAP + 16.0);
    }
}
