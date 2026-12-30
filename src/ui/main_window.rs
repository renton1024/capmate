//! Compact main control window: minimal controls, collapsible transcript history.

use crate::{
    session::{Command, Session},
    settings,
    state::{GlobalUiState, Phase, UiState},
    ui::{
        SessionHandle, components, settings_window, source_picker, theme, transcript_panel,
        window_manager,
    },
};
use gpui_kit::{
    AnyWindowHandle,
    component::{button::Button, switch::Switch},
    prelude::*,
    size, *,
};
use gpui_kit_assets::IconName;

pub struct MainWindow {
    session: Session,
    state: Entity<UiState>,
    window_handle: Option<AnyWindowHandle>,
    layout_flags: Option<(bool, bool)>,
}

impl MainWindow {
    pub fn new(handle: SessionHandle, cx: &mut Context<Self>) -> Self {
        let state = cx.global::<GlobalUiState>().0.clone();
        cx.observe(
            &state,
            |this: &mut Self, entity: Entity<UiState>, cx: &mut Context<Self>| {
                let s = entity.read(cx);
                let video = s.record_video && s.settings.save_video;
                let expanded = !s.transcript_collapsed;
                let flags = (video, expanded);
                if this.layout_flags != Some(flags) {
                    this.layout_flags = Some(flags);
                    if let Some(handle) = this.window_handle {
                        let height = content_height(video, expanded);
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

/// Content height adapts to the visible panels so the main window stays compact
/// when panels are collapsed and never clips controls when both are shown.
pub(crate) fn content_height(video: bool, expanded: bool) -> f32 {
    let mut h = 280.0;
    if video {
        h += 160.0;
    }
    if expanded {
        h += 140.0;
    }
    h
}

impl Render for MainWindow {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.window_handle.is_none() {
            self.window_handle = Some(window.window_handle());
        }
        let state = self.state.read(cx).clone();
        let recording = state.phase != Phase::Idle;

        div()
            .size_full()
            .bg(rgb(theme::CANVAS))
            .text_color(rgb(theme::TEXT))
            .p(px(12.))
            .flex()
            .flex_col()
            .gap_2()
            // Prevent fixed-height rows from being squeezed into each other
            // when the transcript area grows.
            .child(header(&self.session, &state))
            .child(controls(&self.session, &state, recording))
            .child(status_row(&state))
            .when_some(state.error.clone(), |this, err| {
                this.child(banner(err, theme::RECORD, theme::RECORD_SOFT))
            })
            .when_some(state.notice.clone(), |this, note| {
                this.child(banner(note, theme::CYAN, theme::ACCENT_SOFT))
            })
            .when(state.record_video && state.settings.save_video, |this| {
                this.child(source_picker::source_picker(&self.session, &state))
            })
            .child(transcript_panel::transcript(&self.session, &state))
            .child(footer(&state))
    }
}

fn banner(text: String, fg: u32, bg: u32) -> Div {
    div()
        .flex_shrink_0()
        .px_2p5()
        .py_1p5()
        .rounded(px(8.))
        .bg(rgb(bg))
        .text_xs()
        .text_color(rgb(fg))
        .child(text)
}

fn header(session: &Session, state: &UiState) -> Div {
    let (dot, label, fg, bg) = match state.phase {
        Phase::Idle => (theme::MUTED, "待命", theme::TEXT_SUB, theme::SURFACE_ALT),
        Phase::Starting => (theme::ACCENT, "启动中", theme::ACCENT, theme::ACCENT_SOFT),
        Phase::Recording => (theme::RECORD, "录制中", theme::RECORD, theme::RECORD_SOFT),
        Phase::Stopping => (theme::WARN, "保存中", theme::WARN, theme::SURFACE_ALT),
    };
    let settings = session.clone();
    let mini = session.clone();
    div()
        .flex()
        .flex_shrink_0()
        .items_center()
        .justify_between()
        .gap_2()
        .child(
            div()
                .flex()
                .items_center()
                .gap_2()
                .child(components::icon_badge(
                    IconName::AudioWaveform,
                    theme::TEXT,
                    theme::ACCENT,
                    13.0,
                ))
                .child(
                    div()
                        .text_base()
                        .font_weight(FontWeight::BOLD)
                        .child("Capmate"),
                )
                .child(components::pill("离线", theme::CYAN, theme::SURFACE_ALT)),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap_2()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_1_5()
                        .px_2p5()
                        .py_1()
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
                )
                .child(
                    Button::new("minimize-taskbar")
                        .icon(IconName::Minimize)
                        .compact()
                        .tooltip("最小化到任务栏 (⌘M)")
                        .on_click(move |_, _, cx| {
                            window_manager::minimize_to_taskbar(cx);
                        }),
                )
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

fn controls(session: &Session, state: &UiState, recording: bool) -> Div {
    let toggle = session.clone();
    let video = session.clone();
    let can_record_video = state.settings.save_video;
    components::card()
        .p_2p5()
        .flex_shrink_0()
        .flex()
        .items_center()
        .justify_between()
        .gap_3()
        .child(
            div()
                .id("toggle-session")
                .flex_shrink_0()
                .flex()
                .items_center()
                .gap_2()
                .px_4()
                .py_2()
                .rounded(px(10.))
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
                        .child(if recording {
                            "停止并保存"
                        } else {
                            "开始录制"
                        }),
                ),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap_2()
                .when(can_record_video, |this| {
                    this.child(
                        div()
                            .flex()
                            .items_center()
                            .gap_1_5()
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(rgb(theme::TEXT_SUB))
                                    .child("画面"),
                            )
                            .child(
                                Switch::new("toggle-video")
                                    .checked(state.record_video)
                                    .color(rgb(theme::ACCENT))
                                    .on_click(move |_, _, _| {
                                        video.send(Command::ToggleVideo);
                                    }),
                            ),
                    )
                }),
        )
}

fn status_row(state: &UiState) -> Div {
    let model_hint = if !state.model_ready {
        "正在加载本地模型…"
    } else {
        state.status.as_str()
    };
    div()
        .flex()
        .flex_shrink_0()
        .items_center()
        .gap_2()
        .child(components::level_meter(
            state.audio_level,
            state.phase == Phase::Recording,
        ))
        .child(
            div()
                .flex_1()
                .overflow_hidden()
                .text_xs()
                .text_color(rgb(theme::MUTED))
                .child(model_hint.to_string()),
        )
        .when_some(state.latency_ms, |this, ms| {
            this.child(components::pill(
                format!("{ms}ms"),
                theme::CYAN,
                theme::SURFACE_ALT,
            ))
        })
}

fn footer(state: &UiState) -> Div {
    let files = if state.last_files.is_empty() {
        state.settings.output_dir.to_string_lossy().into_owned()
    } else {
        format!("最近保存 · {}", state.last_files.join(" · "))
    };
    div()
        .flex()
        .flex_shrink_0()
        .items_center()
        .justify_between()
        .gap_2()
        .child(
            div()
                .flex()
                .items_center()
                .gap_1()
                .flex_1()
                .overflow_hidden()
                .child(
                    div()
                        .text_color(rgb(theme::MUTED))
                        .child(IconName::FolderOpen),
                )
                .child(div().text_xs().text_color(rgb(theme::MUTED)).child(files)),
        )
        .child(
            div()
                .text_xs()
                .text_color(rgb(theme::MUTED))
                .child(format!("v{}", settings::APP_VERSION)),
        )
}
