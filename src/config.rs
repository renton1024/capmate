//! Bundled resource paths and output locations.
//! All models and the FFmpeg sidecar are prepared before packaging; the app
//! never downloads assets at runtime.

use anyhow::{Context, Result, bail};
use std::path::{Path, PathBuf};

pub const AUDIO_RATE: u32 = 48_000;
pub const AUDIO_CHANNELS: u16 = 1;
pub const VIDEO_FPS: u32 = 30;
pub const ASR_MODEL: &str = "qwen3-asr-1.7b-q4_k.gguf";
pub const ASR_BACKEND: &str = "qwen3";
pub const VAD_MODEL: &str = "ggml-silero-v5.1.2.bin";

/// Locate the bundled resources directory across dev runs and installed apps.
pub fn resources_dir() -> PathBuf {
    if let Ok(dir) = std::env::var("CAPMATE_RESOURCES") {
        return PathBuf::from(dir);
    }
    let exe = std::env::current_exe().unwrap_or_else(|_| PathBuf::from("."));
    let exe_dir = exe.parent().unwrap_or(Path::new("."));
    let candidates = [
        exe_dir.join("Resources"), // macOS .app bundle (resources beside exe)
        exe_dir.join("..").join("Resources"), // macOS .app bundle (Contents/Resources)
        exe_dir.join("resources"), // portable / Linux / Windows layout
        exe_dir.join("..").join("resources"),
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("resources"),
    ];
    candidates
        .iter()
        .find(|p| p.join("models").join(ASR_MODEL).is_file())
        .cloned()
        .unwrap_or_else(|| candidates[3].clone())
}

pub fn model_path(file_name: &str) -> PathBuf {
    resources_dir().join("models").join(file_name)
}

/// Pre-bundled FFmpeg binary used for video encoding and muxing.
pub fn ffmpeg_path() -> PathBuf {
    if let Ok(path) = std::env::var("CAPMATE_FFMPEG") {
        return PathBuf::from(path);
    }
    let bin = if cfg!(windows) {
        "ffmpeg.exe"
    } else {
        "ffmpeg"
    };
    let bundled = resources_dir().join("bin").join(bin);
    if bundled.is_file() {
        bundled
    } else {
        ffmpeg_sidecar::paths::ffmpeg_path()
    }
}

/// Verify the pre-bundled models exist; never download at runtime.
pub fn ensure_bundled_models() -> Result<(PathBuf, PathBuf)> {
    let asr = model_path(ASR_MODEL);
    let vad = model_path(VAD_MODEL);
    for (name, path) in [("Qwen3-ASR-1.7B", &asr), ("Silero VAD", &vad)] {
        let len = std::fs::metadata(path)
            .with_context(|| format!("{name} model missing at {}", path.display()))?
            .len();
        if len < 1024 {
            bail!(
                "{name} model at {} looks incomplete ({len} bytes)",
                path.display()
            );
        }
    }
    Ok((asr, vad))
}

/// Default output directory used when no custom path is configured.
pub fn default_output_dir() -> PathBuf {
    let home = std::env::var("HOME")
        .or_else(|_| std::env::var("USERPROFILE"))
        .unwrap_or_else(|_| ".".to_string());
    PathBuf::from(home).join("Documents").join("Capmate")
}

/// Ensure a user-configured output directory exists before writing files.
pub fn prepare_output_dir(dir: &Path) -> Result<PathBuf> {
    std::fs::create_dir_all(dir).with_context(|| format!("创建保存目录 {}", dir.display()))?;
    Ok(dir.to_path_buf())
}

pub fn session_stem() -> String {
    chrono::Local::now()
        .format("capmate-%Y%m%d-%H%M%S")
        .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bundled_resources_are_resolved() {
        let (asr, vad) = ensure_bundled_models().expect("models must be bundled");
        assert!(asr.is_file());
        assert!(vad.is_file());
        assert!(ffmpeg_path().is_file(), "FFmpeg binary must be bundled");
    }
}
