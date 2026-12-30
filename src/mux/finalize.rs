//! Mux the encoded video and recorded WAV audio into one MP4 file.

use crate::config;
use anyhow::{Context, Result};
use ffmpeg_sidecar::command::FfmpegCommand;
use std::path::{Path, PathBuf};

pub fn mux(video_only: &Path, audio_wav: &Path, final_mp4: &Path) -> Result<PathBuf> {
    let mut cmd = FfmpegCommand::new_with_path(config::ffmpeg_path());
    cmd.overwrite()
        .args(["-hide_banner", "-loglevel", "error"])
        .arg("-i")
        .arg(video_only.as_os_str())
        .arg("-i")
        .arg(audio_wav.as_os_str())
        .args([
            "-map",
            "0:v:0",
            "-map",
            "1:a:0",
            "-c:v",
            "copy",
            "-c:a",
            "aac",
            "-b:a",
            "128k",
            "-shortest",
        ])
        .arg(final_mp4.as_os_str());

    let mut child = cmd.spawn().context("启动 FFmpeg 封装失败")?;
    let status = child.wait()?;
    if !status.success() {
        anyhow::bail!("FFmpeg 音视频封装失败（退出码 {status:?}）");
    }
    // Caller decides which intermediate files to keep according to settings.
    Ok(final_mp4.to_path_buf())
}
