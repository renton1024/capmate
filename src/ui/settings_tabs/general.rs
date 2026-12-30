//! General tab: output directory and save toggles.

use super::patch;
use crate::{
    session::Session,
    settings::Settings,
    ui::{components, settings_controls as ctl, theme},
};
use gpui_kit::{component::button::Button, *};
use gpui_kit_assets::IconName;

pub fn render(session: &Session, s: &Settings) -> Div {
    let browse = session.clone();
    let open = session.clone();
    let audio = session.clone();
    let video = session.clone();
    let text = session.clone();

    div()
        .flex()
        .flex_col()
        .gap_3()
        .child(ctl::section(
            "保存位置",
            "录音、视频与转写文本都会保存在此目录",
            div()
                .flex()
                .flex_col()
                .gap_2()
                .child(
                    components::card()
                        .px_3()
                        .py_2()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap_2()
                        .child(
                            div()
                                .flex_1()
                                .overflow_hidden()
                                .text_xs()
                                .text_color(rgb(theme::TEXT))
                                .child(s.output_dir.to_string_lossy().into_owned()),
                        )
                        .child(
                            Button::new("browse-output")
                                .icon(IconName::FolderSearch)
                                .compact()
                                .label("浏览…")
                                .on_click(move |_, _, _| {
                                    if let Some(dir) = rfd::FileDialog::new().pick_folder() {
                                        patch(&browse, |next| next.output_dir = dir);
                                    }
                                }),
                        ),
                )
                .child(ctl::action_button(
                    "open-output-dir",
                    IconName::FolderOpen,
                    "打开输出目录",
                    move |_, _, _| {
                        let dir = open.settings().output_dir;
                        let _ = std::fs::create_dir_all(&dir);
                        #[cfg(target_os = "macos")]
                        let _ = std::process::Command::new("open").arg(dir).spawn();
                        #[cfg(target_os = "windows")]
                        let _ = std::process::Command::new("explorer").arg(dir).spawn();
                        #[cfg(target_os = "linux")]
                        let _ = std::process::Command::new("xdg-open").arg(dir).spawn();
                    },
                )),
        ))
        .child(ctl::section(
            "保存内容",
            "音频始终会被采集用于实时转写，这里的开关决定是否写入磁盘",
            div()
                .flex()
                .flex_col()
                .gap_2p5()
                .child(ctl::toggle_row(
                    "save-audio",
                    "保存音频",
                    "纯音频保存 WAV；录屏时作为 MP4 音轨",
                    s.save_audio,
                    move |_, _, _| patch(&audio, |next| next.save_audio = !next.save_audio),
                ))
                .child(ctl::toggle_row(
                    "save-video",
                    "保存视频",
                    "关闭后主界面不提供录屏开关，仅录音与转写",
                    s.save_video,
                    move |_, _, _| patch(&video, |next| next.save_video = !next.save_video),
                ))
                .child(ctl::toggle_row(
                    "save-transcript",
                    "保存转写文本",
                    "同时输出 txt / srt / vtt 三种格式",
                    s.save_transcript,
                    move |_, _, _| {
                        patch(&text, |next| next.save_transcript = !next.save_transcript)
                    },
                )),
        ))
}
