//! Persistent user settings shared by the UI and all worker pipelines.
//! Settings are stored as JSON in the platform's standard config directory.

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum SubtitleStyle {
    /// Rounded translucent caption card with a small header.
    #[default]
    Card,
    /// Borderless, fully transparent overlay with text only.
    Transparent,
}

impl SubtitleStyle {
    pub const ALL: [Self; 2] = [Self::Card, Self::Transparent];
    pub fn label(self) -> &'static str {
        match self {
            Self::Card => "悬浮卡片",
            Self::Transparent => "透明背景",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum TranscriptionLanguage {
    #[default]
    Zh,
    En,
    Auto,
}

impl TranscriptionLanguage {
    pub const ALL: [Self; 3] = [Self::Zh, Self::En, Self::Auto];
    pub fn label(self) -> &'static str {
        match self {
            Self::Zh => "中文优先",
            Self::En => "英文",
            Self::Auto => "自动检测",
        }
    }
    pub fn whisper_code(self) -> Option<&'static str> {
        match self {
            Self::Zh => Some("zh"),
            Self::En => Some("en"),
            Self::Auto => None,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    // General / output
    pub output_dir: PathBuf,
    pub save_audio: bool,
    pub save_video: bool,
    pub save_transcript: bool,

    // Recording parameters
    pub record_video: bool,
    pub video_fps: u32,
    pub video_crf: u32,
    pub video_preset: String,

    // Transcription & subtitle parameters
    pub language: TranscriptionLanguage,
    pub asr_threads: usize,
    pub subtitle_style: SubtitleStyle,
    pub subtitle_font_size: f32,
    pub subtitle_visible: bool,

    // UI preferences
    pub transcript_collapsed: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            output_dir: crate::config::default_output_dir(),
            save_audio: true,
            save_video: true,
            save_transcript: true,
            record_video: false,
            video_fps: crate::config::VIDEO_FPS,
            video_crf: 23,
            video_preset: "ultrafast".into(),
            language: TranscriptionLanguage::Zh,
            asr_threads: 4,
            subtitle_style: SubtitleStyle::Transparent,
            subtitle_font_size: 26.0,
            subtitle_visible: true,
            transcript_collapsed: false,
        }
    }
}

impl Settings {
    pub fn settings_path() -> PathBuf {
        if let Ok(dir) = std::env::var("CAPMATE_CONFIG_DIR") {
            return PathBuf::from(dir).join("settings.json");
        }
        let base = if cfg!(target_os = "macos") {
            std::env::var("HOME")
                .map(|h| PathBuf::from(h).join("Library/Application Support"))
                .unwrap_or_else(|_| PathBuf::from("."))
                .join("Capmate")
        } else if cfg!(target_os = "windows") {
            std::env::var("APPDATA")
                .map(PathBuf::from)
                .unwrap_or_else(|_| PathBuf::from("."))
                .join("Capmate")
        } else {
            std::env::var("XDG_CONFIG_HOME")
                .map(PathBuf::from)
                .unwrap_or_else(|_| {
                    std::env::var("HOME")
                        .map(|h| PathBuf::from(h).join(".config"))
                        .unwrap_or_else(|_| PathBuf::from("."))
                })
                .join("capmate")
        };
        base.join("settings.json")
    }

    pub fn load() -> Self {
        let path = Self::settings_path();
        let Ok(raw) = std::fs::read_to_string(&path) else {
            return Self::default();
        };
        match serde_json::from_str::<Self>(&raw) {
            Ok(mut settings) => {
                settings.clamp();
                settings
            }
            Err(err) => {
                tracing::warn!(?err, "failed to parse settings; using defaults");
                Self::default()
            }
        }
    }

    pub fn save(&self) -> Result<()> {
        let path = Self::settings_path();
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)
                .with_context(|| format!("创建配置目录 {}", parent.display()))?;
        }
        let json = serde_json::to_string_pretty(self).context("序列化设置失败")?;
        std::fs::write(&path, json).with_context(|| format!("写入设置 {}", path.display()))?;
        Ok(())
    }

    /// Keep all persisted values inside safe bounds.
    pub fn clamp(&mut self) {
        if self.output_dir.as_os_str().is_empty() {
            self.output_dir = crate::config::default_output_dir();
        }
        self.video_fps = self.video_fps.clamp(10, 60);
        self.video_crf = self.video_crf.clamp(16, 35);
        if !matches!(
            self.video_preset.as_str(),
            "ultrafast" | "veryfast" | "fast"
        ) {
            self.video_preset = "ultrafast".into();
        }
        self.asr_threads = self.asr_threads.clamp(1, 8);
        self.subtitle_font_size = self.subtitle_font_size.clamp(14.0, 48.0);
        if !self.save_video {
            self.record_video = false;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_roundtrip_and_clamp() {
        let mut s = Settings {
            video_fps: 999,
            asr_threads: 0,
            subtitle_font_size: 200.0,
            subtitle_style: SubtitleStyle::Transparent,
            ..Default::default()
        };
        s.clamp();
        assert_eq!(s.video_fps, 60);
        assert_eq!(s.asr_threads, 1);
        assert_eq!(s.subtitle_font_size, 48.0);
        let json = serde_json::to_string(&s).unwrap();
        let back: Settings = serde_json::from_str(&json).unwrap();
        assert_eq!(back.subtitle_style, SubtitleStyle::Transparent);
    }
}
