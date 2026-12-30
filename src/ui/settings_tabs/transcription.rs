//! Transcription tab: language, inference threads, subtitle style & size.

use super::patch;
use crate::{
    session::Session,
    settings::{Settings, SubtitleStyle, TranscriptionLanguage},
    ui::{settings_controls as ctl, theme},
};
use gpui_kit::{component::button::Button, *};
use gpui_kit_assets::IconName;

pub fn render(session: &Session, s: &Settings) -> Div {
    let lang = session.clone();
    let style = session.clone();
    let font_minus = session.clone();
    let font_plus = session.clone();
    let visible = session.clone();
    let threads = session.clone();
    let collapse = session.clone();

    div()
        .flex()
        .flex_col()
        .gap_3()
        .child(ctl::section(
            "转写参数",
            "全部由随应用打包的本地 Whisper-large-v3-turbo 完成",
            div()
                .flex()
                .flex_col()
                .gap_3()
                .child(ctl::choice_row(
                    "识别语言",
                    TranscriptionLanguage::ALL
                        .into_iter()
                        .map(|v| (v, v.label()))
                        .collect(),
                    s.language,
                    move |val| patch(&lang, |next| next.language = val),
                ))
                .child(ctl::choice_row(
                    "推理线程数",
                    vec![(2, "2"), (4, "4（推荐）"), (6, "6"), (8, "8")],
                    s.asr_threads,
                    move |val| patch(&threads, |next| next.asr_threads = val),
                )),
        ))
        .child(ctl::section(
            "悬浮字幕样式",
            "卡片样式支持拖拽移动；透明背景为纯文字叠加",
            div()
                .flex()
                .flex_col()
                .gap_3()
                .child(ctl::choice_row(
                    "背景样式",
                    SubtitleStyle::ALL
                        .into_iter()
                        .map(|v| (v, v.label()))
                        .collect(),
                    s.subtitle_style,
                    move |val| patch(&style, |next| next.subtitle_style = val),
                ))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap_2()
                        .child(
                            div()
                                .text_xs()
                                .text_color(rgb(theme::TEXT_SUB))
                                .child("字幕字号"),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_1()
                                .child(
                                    Button::new("settings-font-smaller")
                                        .icon(IconName::Minus)
                                        .compact()
                                        .on_click(move |_, _, _| {
                                            patch(&font_minus, |next| {
                                                next.subtitle_font_size =
                                                    (next.subtitle_font_size - 2.0).max(14.0)
                                            });
                                        }),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(rgb(theme::TEXT))
                                        .child(format!("{:.0} px", s.subtitle_font_size)),
                                )
                                .child(
                                    Button::new("settings-font-larger")
                                        .icon(IconName::Plus)
                                        .compact()
                                        .on_click(move |_, _, _| {
                                            patch(&font_plus, |next| {
                                                next.subtitle_font_size =
                                                    (next.subtitle_font_size + 2.0).min(48.0)
                                            });
                                        }),
                                ),
                        ),
                )
                .child(ctl::toggle_row(
                    "subtitle-visible",
                    "显示悬浮字幕",
                    "也可使用 ⌘/Ctrl+H 临时隐藏",
                    s.subtitle_visible,
                    move |_, _, _| {
                        patch(&visible, |next| {
                            next.subtitle_visible = !next.subtitle_visible
                        })
                    },
                ))
                .child(ctl::toggle_row(
                    "transcript-collapsed",
                    "默认收起历史字幕",
                    "下次启动时收起主界面下方的历史字幕面板",
                    s.transcript_collapsed,
                    move |_, _, _| {
                        patch(&collapse, |next| {
                            next.transcript_collapsed = !next.transcript_collapsed
                        })
                    },
                )),
        ))
}
