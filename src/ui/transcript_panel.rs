//! Collapsible live transcript panel showing committed subtitle segments.

use crate::{
    session::{Command, Session},
    state::UiState,
    ui::{components, theme},
};
use gpui_kit::{
    component::{button::Button, scroll::ScrollableElement},
    *,
};
use gpui_kit_assets::IconName;

pub fn height(expanded: bool) -> f32 {
    if expanded { 150. } else { 34. }
}

pub fn transcript(session: &Session, state: &UiState) -> Div {
    if state.transcript_collapsed {
        return collapsed(session, state);
    }
    expanded(session, state)
}

fn collapsed(session: &Session, state: &UiState) -> Div {
    let toggle = session.clone();
    components::card()
        .h(px(height(false)))
        .px_3()
        .flex_shrink_0()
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
                        .child(IconName::PanelBottomClose),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(rgb(theme::TEXT_SUB))
                        .child(format!("历史字幕已收起 · {} 条", state.segments.len())),
                ),
        )
        .child(
            Button::new("expand-transcript")
                .icon(IconName::ChevronUp)
                .compact()
                .tooltip("展开历史字幕")
                .on_click(move |_, _, _| toggle.send(Command::ToggleTranscript)),
        )
}

fn expanded(session: &Session, state: &UiState) -> Div {
    let toggle = session.clone();
    let mut body = div().flex().flex_col().gap_1();
    if state.segments.is_empty() {
        body = body.child(
            div()
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap_2()
                .py_6()
                .child(
                    div()
                        .text_color(rgb(theme::MUTED))
                        .child(IconName::Captions),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(rgb(theme::MUTED))
                        .child("开始录制后显示实时转写历史"),
                ),
        );
    } else {
        for (idx, seg) in state.segments.iter().enumerate() {
            body = body.child(
                div()
                    .id(("segment", idx))
                    .flex()
                    .flex_shrink_0()
                    .gap_2()
                    .px_2()
                    .py_1()
                    .rounded(px(8.))
                    .hover(|style| style.bg(rgb(theme::SURFACE_ALT)))
                    .child(
                        div()
                            .flex_shrink_0()
                            .text_xs()
                            .text_color(rgb(theme::CYAN))
                            .child(format_time(seg.start_sec)),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.))
                            .text_sm()
                            .text_color(rgb(theme::TEXT))
                            .child(seg.text.trim().to_string()),
                    ),
            );
        }
    }

    components::card()
        .h(px(height(true)))
        .flex_shrink_0()
        .flex()
        .flex_col()
        .gap_2()
        .p_3()
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_1_5()
                        .child(
                            div()
                                .text_color(rgb(theme::ACCENT))
                                .child(IconName::FileText),
                        )
                        .child(
                            div()
                                .text_xs()
                                .font_weight(FontWeight::SEMIBOLD)
                                .child("历史字幕"),
                        )
                        .child(components::pill(
                            format!("{} 条", state.segments.len()),
                            theme::TEXT_SUB,
                            theme::SURFACE_ALT,
                        )),
                )
                .child(
                    Button::new("collapse-transcript")
                        .icon(IconName::ChevronDown)
                        .compact()
                        .tooltip("收起历史字幕")
                        .on_click(move |_, _, _| toggle.send(Command::ToggleTranscript)),
                ),
        )
        .child(div().flex_1().overflow_y_scrollbar().child(body))
}

fn format_time(sec: f64) -> String {
    let m = (sec / 60.0).floor() as u64;
    let s = (sec % 60.0).floor() as u64;
    format!("{m:02}:{s:02}")
}
