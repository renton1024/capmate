//! Small popup menus anchored to the main window: audio source switcher and
//! screen/window picker. They are separate popup windows so they never clip
//! against the compact main window.

use crate::{
    capture::sources,
    session::{Command, Session},
    settings::{AudioSourceMode, Settings},
    state::{GlobalUiState, Phase, UiState},
    ui::{native_close, theme, window_manager},
};
use gpui_kit::{
    AnyWindowHandle, App, Bounds, Global, Pixels, TitlebarOptions, WindowBackgroundAppearance,
    WindowBounds, WindowKind, WindowOptions, component::scroll::ScrollableElement, point,
    prelude::*, px, size, *,
};
use gpui_kit_assets::IconName;

const AUDIO_TITLE: &str = "Capmate Audio Menu";
const SOURCE_TITLE: &str = "Capmate Source Menu";
const AUDIO_WIDTH: f32 = 224.;
// p_2 (16) + title (16) + gap_2 (8) + 3 × 36 rows + 2 × gap_1 (8) + border (2) = 158
const AUDIO_HEIGHT: f32 = 168.;
const SOURCE_WIDTH: f32 = 380.;
const SOURCE_HEIGHT: f32 = 320.;

#[derive(Default)]
pub struct MenuHandles {
    pub audio: Option<AnyWindowHandle>,
    pub source: Option<AnyWindowHandle>,
}

impl Global for MenuHandles {}

pub fn close_all(cx: &mut App) {
    close_audio(cx);
    close_source(cx);
}

pub fn close_audio(cx: &mut App) {
    let handle = cx.global_mut::<MenuHandles>().audio.take();
    close_named(cx, AUDIO_TITLE, handle);
}

pub fn close_source(cx: &mut App) {
    let handle = cx.global_mut::<MenuHandles>().source.take();
    close_named(cx, SOURCE_TITLE, handle);
}

fn close_named(cx: &mut App, title: &'static str, handle: Option<AnyWindowHandle>) {
    let Some(handle) = handle else {
        return;
    };
    // Native close re-enters AppKit synchronously; defer it until the current
    // GPUI event/update borrow has been released.
    cx.defer(move |cx| {
        native_close::close_window_by_title(title);
        let _ = handle.update(cx, |_, window, _| window.remove_window());
    });
}

pub fn toggle_audio(cx: &mut App, session: Session, anchor: WindowBounds) {
    if cx.global::<MenuHandles>().audio.is_some() {
        close_audio(cx);
        return;
    }
    close_source(cx);
    let bounds = place_audio(cx, anchor_bounds(cx, anchor));
    let options = popup_options(AUDIO_TITLE, bounds);
    let task = cx.open_window(options, move |_, cx| {
        cx.new(|cx| {
            let state = cx.global::<GlobalUiState>().0.clone();
            cx.observe(&state, |_, _, cx| cx.notify()).detach();
            AudioMenu {
                session: session.clone(),
                state,
            }
        })
    });
    cx.spawn(async move |app| {
        if let Ok(window) = task.await {
            app.update(|cx| cx.global_mut::<MenuHandles>().audio = Some(*window));
        }
    })
    .detach();
}

pub fn toggle_source(cx: &mut App, session: Session, anchor: WindowBounds) {
    if cx.global::<MenuHandles>().source.is_some() {
        close_source(cx);
        return;
    }
    close_audio(cx);
    // Opening the picker is an explicit user action: allow the OS to prompt
    // for screen recording permission once.
    session.send(Command::OpenSourcePicker);
    let bounds = place(
        cx,
        anchor_bounds(cx, anchor),
        SOURCE_WIDTH,
        SOURCE_HEIGHT,
        true,
    );
    let options = popup_options(SOURCE_TITLE, bounds);
    let task = cx.open_window(options, move |_, cx| {
        cx.new(|cx| {
            let state = cx.global::<GlobalUiState>().0.clone();
            cx.observe(&state, |_, _, cx| cx.notify()).detach();
            SourceMenu {
                session: session.clone(),
                state,
            }
        })
    });
    cx.spawn(async move |app| {
        if let Ok(window) = task.await {
            app.update(|cx| cx.global_mut::<MenuHandles>().source = Some(*window));
        }
    })
    .detach();
}

fn popup_options(title: &str, bounds: Bounds<Pixels>) -> WindowOptions {
    WindowOptions {
        kind: WindowKind::PopUp,
        window_background: WindowBackgroundAppearance::Transparent,
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        titlebar: Some(TitlebarOptions {
            title: Some(title.into()),
            appears_transparent: true,
            traffic_light_position: None,
        }),
        #[cfg(target_os = "linux")]
        window_decorations: Some(gpui_kit::WindowDecorations::Client),
        focus: false,
        show: true,
        is_resizable: false,
        is_movable: false,
        is_minimizable: false,
        ..Default::default()
    }
}

fn anchor_bounds(cx: &App, bounds: WindowBounds) -> Bounds<Pixels> {
    match bounds {
        WindowBounds::Windowed(b) => b,
        _ => window_manager::centered_bounds(cx, window_manager::MAIN_WIDTH, 160., false),
    }
}

fn place_audio(cx: &App, anchor: Bounds<Pixels>) -> Bounds<Pixels> {
    let w = px(AUDIO_WIDTH);
    let h = px(AUDIO_HEIGHT);
    let mut x = anchor.origin.x + anchor.size.width - w - px(20.);
    // Below the header + controls row so the popup never covers its trigger.
    let mut y = anchor.origin.y + px(146.);
    if let Some(display) = cx.primary_display() {
        let d = display.visible_bounds();
        x = x
            .max(d.origin.x + px(8.))
            .min(d.origin.x + d.size.width - w - px(8.));
        if y + h > d.origin.y + d.size.height - px(8.) {
            y = anchor.origin.y - h - px(6.);
        }
    }
    Bounds {
        origin: point(x, y),
        size: size(w, h),
    }
}

fn place(cx: &App, anchor: Bounds<Pixels>, width: f32, height: f32, below: bool) -> Bounds<Pixels> {
    let w = px(width);
    let h = px(height);
    let mut x = anchor.origin.x + px(12.);
    let mut y = if below {
        anchor.origin.y + anchor.size.height + px(6.)
    } else {
        anchor.origin.y + px(106.)
    };
    if let Some(display) = cx.primary_display() {
        let d = display.visible_bounds();
        x = x
            .max(d.origin.x + px(8.))
            .min(d.origin.x + d.size.width - w - px(8.));
        y = y.max(d.origin.y + px(8.));
        if y + h > d.origin.y + d.size.height - px(8.) {
            y = (anchor.origin.y - h - px(6.)).max(d.origin.y + px(8.));
        }
    }
    Bounds {
        origin: point(x, y),
        size: size(w, h),
    }
}

fn hide_titlebar(window: &mut Window) {
    #[cfg(target_os = "macos")]
    window.set_native_titlebar_visibility(false);
    #[cfg(not(target_os = "macos"))]
    let _ = window;
}

struct AudioMenu {
    session: Session,
    state: Entity<UiState>,
}

impl Render for AudioMenu {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        hide_titlebar(window);
        let state = self.state.read(cx).clone();
        let active = state.settings.audio_source;
        let mut rows = div().flex().flex_col().gap_1();
        for (idx, mode) in AudioSourceMode::ALL.into_iter().enumerate() {
            let session = self.session.clone();
            let selected = mode == active;
            let icon = match mode {
                AudioSourceMode::All => IconName::AudioLines,
                AudioSourceMode::SystemOnly => IconName::Monitor,
                AudioSourceMode::MicOnly => IconName::Mic,
            };
            rows = rows.child(
                div()
                    .id(("audio-mode", idx))
                    .h(px(36.))
                    .flex()
                    .flex_shrink_0()
                    .items_center()
                    .justify_between()
                    .px_3()
                    .rounded(px(8.))
                    .bg(rgb(if selected {
                        theme::ACCENT_SOFT
                    } else {
                        theme::SURFACE_ALT
                    }))
                    .cursor_pointer()
                    .on_click(move |_, _, cx| {
                        let mut next: Settings = session.settings();
                        next.audio_source = mode;
                        session.send(Command::UpdateSettings(next));
                        close_audio(cx);
                    })
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .text_color(rgb(if selected {
                                theme::ACCENT
                            } else {
                                theme::TEXT_SUB
                            }))
                            .child(icon)
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(rgb(if selected {
                                        theme::TEXT
                                    } else {
                                        theme::TEXT_SUB
                                    }))
                                    .child(mode.label()),
                            ),
                    )
                    .when(selected, |this| {
                        this.child(div().text_color(rgb(theme::ACCENT)).child(IconName::Check))
                    }),
            );
        }
        div()
            .size_full()
            .flex_shrink_0()
            .p_2()
            .rounded(px(12.))
            .bg(rgb(theme::SURFACE))
            .border_1()
            .border_color(rgb(theme::BORDER))
            .flex()
            .flex_col()
            .gap_2()
            .child(
                div()
                    .text_xs()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(theme::MUTED))
                    .child("录音音源"),
            )
            .child(rows)
    }
}

struct SourceMenu {
    session: Session,
    state: Entity<UiState>,
}

impl Render for SourceMenu {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        hide_titlebar(window);
        let state = self.state.read(cx).clone();
        let mut list = div().flex().flex_col().gap_1();
        let permission_missing = state.error.as_deref() == Some(sources::PERMISSION_HINT);
        if state.sources.is_empty() {
            list = list.child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .p_3()
                    .child(div().text_xs().text_color(rgb(theme::MUTED)).child(
                        if permission_missing {
                            "尚未获得屏幕录制权限。完成授权后请退出并重新打开 Capmate。"
                        } else {
                            "正在读取屏幕与窗口列表…"
                        },
                    ))
                    .when(permission_missing, |this| {
                        this.child(
                            gpui_kit::component::button::Button::new("menu-open-privacy")
                                .icon(IconName::Settings2)
                                .label("打开系统设置")
                                .compact()
                                .on_click(|_, _, _| sources::open_privacy_settings()),
                        )
                    }),
            );
        }
        for (idx, option) in state.sources.iter().enumerate() {
            let session = self.session.clone();
            let opt = option.clone();
            let selected = state.selected.as_ref() == Some(option);
            list = list.child(
                div()
                    .id(("source-menu", idx))
                    .flex_shrink_0()
                    .flex()
                    .items_center()
                    .justify_between()
                    .px_3()
                    .py_2()
                    .rounded(px(8.))
                    .bg(rgb(if selected {
                        theme::ACCENT_SOFT
                    } else {
                        theme::SURFACE_ALT
                    }))
                    .cursor_pointer()
                    .on_click(move |_, _, cx| {
                        let mut settings = session.settings();
                        settings.save_video = true;
                        settings.record_video = true;
                        session.send(Command::Select(Some(opt.clone())));
                        session.send(Command::UpdateSettings(settings));
                        if session.snapshot().phase == Phase::Idle {
                            session.send(Command::Toggle);
                        } else {
                            session.send(Command::ShowNotice(Some(
                                "已选择录制画面，下次开始录制时将包含所选屏幕/窗口".into(),
                            )));
                        }
                        close_source(cx);
                    })
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.))
                            .overflow_hidden()
                            .text_xs()
                            .text_color(rgb(if selected {
                                theme::TEXT
                            } else {
                                theme::TEXT_SUB
                            }))
                            .child(option.label.clone()),
                    )
                    .when(selected, |this| {
                        this.child(div().text_color(rgb(theme::ACCENT)).child(IconName::Check))
                    }),
            );
        }
        let refresh = self.session.clone();
        div()
            .size_full()
            .flex_shrink_0()
            .p_2()
            .rounded(px(12.))
            .bg(rgb(theme::SURFACE))
            .border_1()
            .border_color(rgb(theme::BORDER))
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
                            .flex()
                            .items_center()
                            .gap_2()
                            .text_color(rgb(theme::ACCENT))
                            .child(IconName::MonitorPlay)
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child("选择屏幕或窗口"),
                            ),
                    )
                    .child(
                        gpui_kit::component::button::Button::new("menu-refresh-sources")
                            .icon(IconName::Settings2)
                            .compact()
                            .tooltip("刷新列表")
                            .on_click(move |_, _, _| refresh.send(Command::OpenSourcePicker)),
                    ),
            )
            .child(
                div()
                    .flex_1()
                    .min_h(px(0.))
                    .overflow_y_scrollbar()
                    .child(list),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(rgb(theme::MUTED))
                    .child("选择后立即开始录制该画面"),
            )
    }
}
