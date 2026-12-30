//! Local streaming ASR: audio arrives through a bounded ring buffer, and a
//! dedicated Whisper inference thread publishes incremental subtitles.

pub mod align;
pub mod engine;
pub mod hallucination;
pub mod stream;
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
