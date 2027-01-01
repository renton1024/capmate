//! Content for each left-sidebar settings tab.

mod general;
mod recording;
mod transcription;

use crate::{
    session::{Command, Session},
    settings::Settings,
    state::UiState,
    ui::about_window,
};
use gpui_kit::{component::scroll::ScrollableElement, *};
use gpui_kit_assets::IconName;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SettingsTab {
    General,
    Recording,
    Transcription,
    About,
}

impl SettingsTab {
    pub const ALL: [Self; 4] = [
        Self::General,
        Self::Recording,
        Self::Transcription,
        Self::About,
    ];
    pub fn label(self) -> &'static str {
        match self {
            Self::General => "通用与保存",
            Self::Recording => "录制参数",
            Self::Transcription => "转写与字幕",
            Self::About => "关于",
        }
    }
    pub fn icon(self) -> IconName {
        match self {
            Self::General => IconName::FolderOpen,
            Self::Recording => IconName::MonitorPlay,
            Self::Transcription => IconName::Captions,
            Self::About => IconName::Info,
        }
    }
}

pub fn render(tab: SettingsTab, session: &Session, state: &UiState) -> impl IntoElement {
    let body = match tab {
        SettingsTab::General => general::render(session, &state.settings),
        SettingsTab::Recording => recording::render(session, &state.settings),
        SettingsTab::Transcription => transcription::render(session, &state.settings),
        SettingsTab::About => about_window::about_content(),
    };
    div()
        .flex_1()
        .min_w(px(0.))
        .min_h(px(0.))
        .overflow_y_scrollbar()
        .p_4()
        .child(body.flex_shrink_0())
}

/// Read the current canonical settings on the session thread, apply one change,
/// and send the complete snapshot back through the coordinator.
pub(super) fn patch(session: &Session, f: impl FnOnce(&mut Settings)) {
    let mut next = session.settings();
    f(&mut next);
    session.send(Command::UpdateSettings(next));
}
