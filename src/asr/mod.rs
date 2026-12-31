//! Local streaming ASR: audio arrives through a bounded ring buffer, and a
//! dedicated Qwen3-ASR inference thread publishes incremental subtitles.

pub mod align;
pub mod engine;
pub mod hallucination;
pub mod stream;
pub mod subtitle_queue;
pub mod vad;

#[cfg(test)]
mod eval;

use crate::settings::Settings;
use crossbeam_channel::Sender;
use std::path::PathBuf;

pub enum AsrCommand {
    Begin { stem: PathBuf },
    Finish { done: Sender<()> },
    UpdateSettings(Settings),
    Shutdown,
}
