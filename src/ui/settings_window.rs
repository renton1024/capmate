//! Settings window with a left-sidebar tabbed layout.

use crate::{
    session::Session,
    settings,
    state::{GlobalUiState, UiState},
    ui::{about_window, settings_tabs, theme},
};
use gpui_kit::*;

static SETTINGS_OPEN: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub fn open(cx: &mut App, session: Session) {
    use std::sync::atomic::Ordering;
    if SETTINGS_OPEN.swap(true, Ordering::SeqCst) {
        return;
    }
    let bounds = about_window::centered_bounds(cx, px(720.), px(580.));
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        titlebar: Some(TitlebarOptions {
            title: Some("设置 · Capmate".into()),
            ..Default::default()
        }),
        window_min_size: Some(size(px(620.), px(460.))),
        ..Default::default()
    };
    gpui_kit::open_window(options, cx, move |_, cx| {
        cx.new(|cx| SettingsWindow::new(session.clone(), cx))
    })
    .detach_and_log_err(cx);
}

pub struct SettingsWindow {
    session: Session,
    state: Entity<UiState>,
    tab: settings_tabs::SettingsTab,
}

impl SettingsWindow {
    fn new(session: Session, cx: &mut Context<Self>) -> Self {
        let state = cx.global::<GlobalUiState>().0.clone();
        cx.observe(&state, |_, _, cx| cx.notify()).detach();
        Self {
            session,
            state,
            tab: settings_tabs::SettingsTab::General,
        }
    }

    fn sidebar(&self, cx: &mut Context<Self>) -> Div {
        let mut tabs = div().flex().flex_col().gap_1();
        for (idx, tab) in settings_tabs::SettingsTab::ALL.iter().enumerate() {
            let selected = *tab == self.tab;
            let target = *tab;
            tabs = tabs.child(
                div()
                    .id(("settings-tab", idx))
                    .flex()
                    .items_center()
                    .gap_2()
                    .px_3()
                    .py_2()
                    .rounded(px(9.))
                    .bg(rgb(if selected {
                        theme::ACCENT_SOFT
                    } else {
                        theme::SURFACE_ALT
                    }))
                    .border_1()
                    .border_color(rgb(if selected {
                        theme::ACCENT
                    } else {
                        theme::BORDER
                    }))
                    .cursor_pointer()
                    .on_click(cx.listener(move |view, _, _, cx| {
                        view.tab = target;
                        cx.notify();
                    }))
                    .text_color(rgb(if selected {
                        theme::TEXT
                    } else {
                        theme::TEXT_SUB
                    }))
                    .child(tab.icon())
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::MEDIUM)
                            .child(tab.label().to_string()),
                    ),
            );
        }
        div()
            .w(px(168.))
            .flex_shrink_0()
            .bg(rgb(theme::SURFACE))
            .border_r_1()
            .border_color(rgb(theme::BORDER))
            .p_3()
            .flex()
            .flex_col()
            .gap_3()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .px_2()
                    .child(div().text_sm().font_weight(FontWeight::BOLD).child("设置")),
            )
            .child(tabs)
    }
}

impl Drop for SettingsWindow {
    fn drop(&mut self) {
        SETTINGS_OPEN.store(false, std::sync::atomic::Ordering::SeqCst);
    }
}

impl Render for SettingsWindow {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let state = self.state.read(cx).clone();
        div()
            .size_full()
            .bg(rgb(theme::CANVAS))
            .text_color(rgb(theme::TEXT))
            .flex()
            .child(self.sidebar(cx))
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.))
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .px_4()
                            .py_3()
                            .border_b_1()
                            .border_color(rgb(theme::BORDER))
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .text_base()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(self.tab.label().to_string()),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(rgb(theme::MUTED))
                                    .child(format!("v{}", settings::APP_VERSION)),
                            ),
                    )
                    .child(settings_tabs::render(self.tab, &self.session, &state)),
            )
    }
}
