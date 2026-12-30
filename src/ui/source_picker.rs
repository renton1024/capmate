//! Screen / window source selector shown when video capture is enabled.

use crate::{
    session::{Command, Session},
    state::{CaptureKind, UiState},
    ui::{components, theme},
};
use gpui_kit::{
    component::{button::Button, scroll::ScrollableElement},
    prelude::*,
    *,
};
use gpui_kit_assets::IconName;

pub fn source_picker(session: &Session, state: &UiState) -> Div {
    let mut list = div().flex().flex_col().gap_1_5();
    if state.sources.is_empty() {
        list = list.child(
            div()
                .p_3()
                .text_sm()
                .text_color(rgb(theme::MUTED))
                .child("未找到可录制的屏幕或窗口"),
        );
    }
    for (idx, option) in state.sources.iter().enumerate() {
        let selected = state.selected.as_ref().is_some_and(|s| s == option);
        let cmd = session.clone();
        let opt = option.clone();
        list = list.child(
            div()
                .id(("source", idx))
                .flex()
                .flex_shrink_0()
                .items_center()
                .justify_between()
                .px_3()
                .py_2()
                .rounded(px(10.))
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
                .on_click(move |_, _, _| cmd.send(Command::Select(Some(opt.clone()))))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(components::icon_badge(
                            if option.kind == CaptureKind::Display {
                                IconName::Monitor
                            } else {
                                IconName::AppWindow
                            },
                            if selected {
                                theme::ACCENT
                            } else {
                                theme::MUTED
                            },
                            theme::SURFACE,
                            14.0,
                        ))
                        .child(
                            div()
                                .text_sm()
                                .text_color(rgb(if selected {
                                    theme::TEXT
                                } else {
                                    theme::TEXT_SUB
                                }))
                                .child(option.label.clone()),
                        ),
                )
                .when(selected, |this| {
                    this.child(div().text_color(rgb(theme::ACCENT)).child(IconName::Check))
                }),
        );
    }

    let refresh = session.clone();
    components::card()
        .p_3()
        .flex_shrink_0()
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
                        .child(
                            div()
                                .text_color(rgb(theme::ACCENT))
                                .child(IconName::MonitorPlay),
                        )
                        .child(
                            div()
                                .text_sm()
                                .font_weight(FontWeight::MEDIUM)
                                .child("选择录制的屏幕或窗口"),
                        ),
                )
                .child(
                    Button::new("refresh-sources")
                        .icon(IconName::Settings2)
                        .compact()
                        .tooltip("刷新列表")
                        .on_click(move |_, _, _| refresh.send(Command::RefreshSources)),
                ),
        )
        .child(div().max_h(px(96.)).overflow_y_scrollbar().child(list))
}
