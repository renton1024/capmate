//! Transcript persistence: plain text plus timestamped SRT/VTT subtitles.

pub mod format;

use crate::state::Segment;
use anyhow::Result;
use parking_lot::Mutex;
use std::{
    path::{Path, PathBuf},
    sync::Arc,
};

#[derive(Clone, Default)]
pub struct TranscriptStore {
    segments: Arc<Mutex<Vec<Segment>>>,
}

impl TranscriptStore {
    pub fn clear(&self) {
        self.segments.lock().clear();
    }

    /// Mirror the UI's merged segment list so saved files match the subtitles.
    pub fn replace_all(&self, segments: &[Segment]) {
        *self.segments.lock() = segments.to_vec();
    }

    pub fn segments(&self) -> Vec<Segment> {
        self.segments.lock().clone()
    }

    /// Save all three formats next to the recording (or in the output folder).
    pub fn save(&self, stem: &Path) -> Result<Vec<PathBuf>> {
        let segments = self.segments();
        let base = stem.parent().unwrap_or(Path::new("."));
        std::fs::create_dir_all(base)?;

        let txt = base.join(format!(
            "{}.txt",
            stem.file_name().unwrap_or_default().to_string_lossy()
        ));
        let srt = base.join(format!(
            "{}.srt",
            stem.file_name().unwrap_or_default().to_string_lossy()
        ));
        let vtt = base.join(format!(
            "{}.vtt",
            stem.file_name().unwrap_or_default().to_string_lossy()
        ));

        std::fs::write(&txt, format::plain_text(&segments))?;
        std::fs::write(&srt, format::srt(&segments))?;
        std::fs::write(&vtt, format::vtt(&segments))?;
        Ok(vec![txt, srt, vtt])
    }
}
