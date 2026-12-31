//! Small always-on-top rectangle at the top of the screen.
//! Double-click it to restore the main window; drag to reposition.

use crate::{
    session::Session,
    state::{GlobalUiState, Phase, UiState},
    ui::{components, drag, theme, window_manager},
};
use gpui_kit::{component::button::Button, prelude::*, *};
use gpui_kit_assets::IconName;

const WIDTH: f32 = 240.;
const HEIGHT: f32 = 44.;

pub fn open(cx: &mut App, session: Session) {
    let bounds = window_manager::centered_bounds(cx, WIDTH, HEIGHT, true);
    let options = WindowOptions {
        kind: WindowKind::PopUp,
        window_background: WindowBackgroundAppearance::Transparent,
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        titlebar: Some(TitlebarOptions {
            title: Some("Capmate Mini".into()),
            appears_transparent: true,
            traffic_light_position: None,
        }),
        focus: false,
        show: true,
        is_resizable: false,
        is_movable: true,
        is_minimizable: false,
        ..Default::default()
    };
    let generation = cx.global::<window_manager::WindowHandles>().generation;
    let task = gpui_kit::open_window(options, cx, move |_, cx| {
        cx.new(|cx| MiniWindow::new(session.clone(), cx))
    });
    cx.spawn(async move |app| {
        if let Ok((window, _)) = task.await {
            app.update(|cx| {
                let slots = cx.global_mut::<window_manager::WindowHandles>();
                if slots.generation == generation {
                    slots.set_mini(window);
                }
            });
        }
    })
    .detach();
}

struct MiniWindow {
    session: Session,
    state: Entity<UiState>,
}

impl MiniWindow {
    fn new(session: Session, cx: &mut Context<Self>) -> Self {
        let state = cx.global::<GlobalUiState>().0.clone();
        cx.observe(&state, |_, _, cx| cx.notify()).detach();
        Self { session, state }
    }
}

impl Render for MiniWindow {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // Keep the native title hidden while preserving an NSWindow title so
        // the window can be closed reliably when restoring the main window.
        // This API is macOS-only in gpui 0.3.
        #[cfg(target_os = "macos")]
        window.set_native_titlebar_visibility(false);
        #[cfg(not(target_os = "macos"))]
        let _ = window;
        let state = self.state.read(cx).clone();
        let recording = state.phase == Phase::Recording;
        let (dot, label, fg) = match state.phase {
            Phase::Idle => (theme::MUTED, "待命", theme::TEXT_SUB),
            Phase::Starting => (theme::ACCENT, "启动中", theme::ACCENT),
            Phase::Recording => (theme::RECORD, "录制中", theme::RECORD),
            Phase::Stopping => (theme::WARN, "保存中", theme::WARN),
        };
        let restore = self.session.clone();
        let expand = self.session.clone();

        let body = div()
            .flex_1()
            .flex()
            .items_center()
            .gap_2()
            .pl_3()
            .cursor_grab()
            .child(div().w(px(8.)).h(px(8.)).rounded_full().bg(rgb(dot)))
            .child(
                div()
                    .text_xs()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(fg))
                    .child(label),
            )
            .child(components::level_meter(state.audio_level, recording));

        let body = drag::draggable_with_double_click(body, move |_, cx| {
            window_manager::open_main(cx, restore.clone());
        });

        div()
            .size_full()
            .flex()
            .items_center()
            .rounded(px(12.))
            .bg(rgba(theme::OVERLAY_BG))
            .border_1()
            .border_color(rgba(theme::OVERLAY_BORDER))
            .shadow(vec![gpui_kit::base::box_shadow(
                px(0.),
                px(2.),
                px(12.),
                px(0.),
                rgba(0x00000099).into(),
            )])
            .child(body)
            .child(
                Button::new("mini-expand")
                    .icon(IconName::Expand)
                    .compact()
                    .tooltip("展开主界面（也可双击小窗）")
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(move |_, _, cx| {
                        window_manager::open_main(cx, expand.clone());
                    }),
            )
    }
}
