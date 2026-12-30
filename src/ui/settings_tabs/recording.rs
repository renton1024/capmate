//! Recording tab: capture mode and video encoding parameters.

use super::patch;
use crate::{
    session::Session,
    settings::Settings,
    ui::{settings_controls as ctl, theme},
};
use gpui_kit::{prelude::FluentBuilder, *};
use gpui_kit_assets::IconName;

pub fn render(session: &Session, s: &Settings) -> Div {
    let record = session.clone();
    let fps = session.clone();
    let crf = session.clone();
    let preset = session.clone();
    let refresh = session.clone();

    div()
        .flex()
        .flex_col()
        .gap_3()
        .child(ctl::section(
            "录屏模式",
            "每次开始录屏前需手动选择要录制的屏幕或窗口",
            div()
                .flex()
                .flex_col()
                .gap_2()
                .when(s.save_video, |this| {
                    this.child(ctl::toggle_row(
                        "record-video",
                        "启用录屏",
                        "开启后在主界面选择屏幕或窗口",
                        s.record_video,
                        move |_, _, _| {
                            patch(&record, |next| next.record_video = !next.record_video)
                        },
                    ))
                })
                .when(!s.save_video, |this| {
                    this.child(
                        div()
                            .text_xs()
                            .text_color(rgb(theme::WARN))
                            .child("「通用与保存」中已关闭视频保存，录屏不可用"),
                    )
                })
                .child(ctl::action_button(
                    "refresh-sources",
                    IconName::RefreshCw,
                    "刷新屏幕与窗口列表",
                    move |_, _, _| refresh.refresh_sources(),
                )),
        ))
        .child(ctl::section(
            "画面编码",
            "使用内置 FFmpeg 与 libx264 编码，实时性优先",
            div()
                .flex()
                .flex_col()
                .gap_3()
                .child(ctl::choice_row(
                    "帧率",
                    vec![
                        (15, "15 fps"),
                        (24, "24 fps"),
                        (30, "30 fps"),
                        (60, "60 fps"),
                    ],
                    s.video_fps,
                    move |val| patch(&fps, |next| next.video_fps = val),
                ))
                .child(ctl::choice_row(
                    "画质（CRF，越小越清晰）",
                    vec![(18, "18 高画质"), (23, "23 均衡"), (28, "28 省空间")],
                    s.video_crf,
                    move |val| patch(&crf, |next| next.video_crf = val),
                ))
                .child(ctl::choice_row(
                    "编码速度",
                    vec![
                        ("ultrafast".to_string(), "最快"),
                        ("veryfast".to_string(), "均衡"),
                        ("fast".to_string(), "更压缩"),
                    ],
                    s.video_preset.clone(),
                    move |val| patch(&preset, |next| next.video_preset = val),
                )),
        ))
}
