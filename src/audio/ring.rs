//! Lock-protected, bounded PCM handoff between audio capture and ASR.
//!
//! Recording (WAV) uses a lossless channel, while ASR reads the freshest audio
//! from this ring. If inference falls behind, stale audio is overwritten rather
//! than blocking the capture thread or accumulating unbounded latency.

use parking_lot::Mutex;
use std::sync::Arc;

const CAPACITY_SAMPLES: usize = 48_000 * 12; // 12 s @ 48 kHz

#[derive(Clone, Default)]
pub struct AudioRing {
    samples: Arc<Mutex<Vec<f32>>>,
}

impl AudioRing {
    pub fn push(&self, chunk: &[f32]) {
        let mut buf = self.samples.lock();
        buf.extend_from_slice(chunk);
        if buf.len() > CAPACITY_SAMPLES {
            let excess = buf.len() - CAPACITY_SAMPLES;
            buf.drain(..excess);
        }
    }

    /// Remove and return up to `max_samples` from the front of the ring.
    pub fn take(&self, max_samples: usize) -> Vec<f32> {
        let mut buf = self.samples.lock();
        let n = max_samples.min(buf.len());
        buf.drain(..n).collect()
    }

    /// Keep only the newest `max_samples`, dropping stale audio so live
    /// subtitles never lag behind by more than a couple of hops.
    pub fn trim_to(&self, max_samples: usize) {
        let mut buf = self.samples.lock();
        if buf.len() > max_samples {
            let excess = buf.len() - max_samples;
            buf.drain(..excess);
        }
    }

    pub fn clear(&self) {
        self.samples.lock().clear();
    }
}
