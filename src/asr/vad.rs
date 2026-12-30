//! Silero VAD speech gate built on whisper.cpp's bundled VAD model.
//!
//! A plain RMS threshold cannot tell speech apart from music, system sounds,
//! keyboard clicks or fan noise — Whisper then hallucinates captions for them.
//! This gate uses the pre-bundled `ggml-silero-v5.1.2.bin` so inference only
//! runs on audio that actually contains a human voice.

use std::path::Path;
use whisper_rs::{WhisperVadContext, WhisperVadContextParams};

/// Silero VAD operates on 512-sample frames at 16 kHz (32 ms each).
const FRAME_SAMPLES: usize = 512;
const PROB_THRESHOLD: f32 = 0.75;
const MIN_CONSECUTIVE_FRAMES: usize = 4; // >= 128 ms of continuous speech
const MIN_SPEECH_RATIO: f32 = 0.18; // >= 18 % of the hop must be speech
const ABSOLUTE_SILENCE_RMS: f32 = 0.002;
const FALLBACK_SPEECH_RMS: f32 = 0.02;

pub struct SpeechGate {
    vad: Option<WhisperVadContext>,
}

impl SpeechGate {
    /// Load the bundled Silero VAD model. Falls back to a conservative RMS
    /// gate if the model cannot be initialised on this machine.
    pub fn load(model_path: &Path, n_threads: usize) -> Self {
        let mut ctx_params = WhisperVadContextParams::default();
        ctx_params.set_n_threads(n_threads.min(4) as i32);
        ctx_params.set_use_gpu(false);
        let vad = match WhisperVadContext::new(&model_path.to_string_lossy(), ctx_params) {
            Ok(ctx) => Some(ctx),
            Err(err) => {
                tracing::warn!(?err, "Silero VAD unavailable, falling back to RMS gate");
                None
            }
        };
        Self { vad }
    }

    /// Decide whether a 16 kHz mono hop contains genuine speech.
    pub fn is_speech(&mut self, samples_16k: &[f32]) -> bool {
        if samples_16k.len() < FRAME_SAMPLES {
            return false;
        }
        let rms =
            (samples_16k.iter().map(|s| s * s).sum::<f32>() / samples_16k.len() as f32).sqrt();
        if rms < ABSOLUTE_SILENCE_RMS {
            return false;
        }
        let Some(vad) = self.vad.as_mut() else {
            return rms >= FALLBACK_SPEECH_RMS;
        };
        if vad.detect_speech(samples_16k).is_err() {
            return false;
        }
        let probs = vad.probabilities();
        if probs.is_empty() {
            return false;
        }
        let mut speech_frames = 0usize;
        let mut max_run = 0usize;
        let mut run = 0usize;
        for &p in probs {
            if p >= PROB_THRESHOLD {
                speech_frames += 1;
                run += 1;
                max_run = max_run.max(run);
            } else {
                run = 0;
            }
        }
        max_run >= MIN_CONSECUTIVE_FRAMES
            && speech_frames as f32 / probs.len() as f32 >= MIN_SPEECH_RATIO
    }

    /// Frame probability statistics for diagnostic evaluation.
    #[cfg(test)]
    pub fn diagnostics(&mut self, samples_16k: &[f32]) -> (f32, f32, usize) {
        let Some(vad) = self.vad.as_mut() else {
            return (0.0, 0.0, 0);
        };
        if vad.detect_speech(samples_16k).is_err() {
            return (0.0, 0.0, 0);
        }
        let probs = vad.probabilities();
        let max = probs.iter().copied().fold(0.0_f32, f32::max);
        let ratio = if probs.is_empty() {
            0.0
        } else {
            probs.iter().filter(|&&p| p >= PROB_THRESHOLD).count() as f32 / probs.len() as f32
        };
        (max, ratio, probs.len())
    }
}
