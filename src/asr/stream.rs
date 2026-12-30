//! Utterance-scoped streaming ASR on top of whisper-rs (whisper.cpp).
//!
//! Whisper is trained on long audio windows; feeding isolated 2-3 s slices
//! produces unstable hypotheses and drops characters. Instead:
//! * Silero VAD delimits utterances and suppresses music, system sounds and
//!   room noise before Whisper ever runs.
//! * Every 0.5 s hop decodes the growing utterance (up to 11 s trailing
//!   context) and publishes the current hypothesis as the live subtitle.
//! * Only the authoritative decode at a natural pause or end of speech is
//!   committed to the transcript. Live drafts never enter saved text, so
//!   there is no draft/final duplication or character loss.

use crate::{
    asr::{hallucination::is_suspicious, vad::SpeechGate},
    settings::Settings,
    state::Segment,
};
use anyhow::{Context, Result};
use std::{path::Path, time::Instant};
use whisper_rs::{
    FullParams, SamplingStrategy, WhisperContext, WhisperContextParameters, WhisperState,
};

const RATE: u32 = 16_000;
const HOP_SEC: f64 = 0.5;
const HOP_SAMPLES: usize = (RATE as f64 * HOP_SEC) as usize;
const CONTEXT_SEC: f64 = 11.0;
const CONTEXT_SAMPLES: usize = (RATE as f64 * CONTEXT_SEC) as usize;
const END_SILENCE_SEC: f64 = 0.9;
const HANGOVER_SAMPLES: usize = (RATE as f64 * 0.36) as usize;
const AUDIO_CTX: i32 = 512;

pub struct StepOutput {
    /// Authoritative subtitle segment, emitted only at utterance boundaries.
    pub committed: Option<Segment>,
    /// Full current hypothesis for the live overlay.
    pub tentative: String,
    pub latency_ms: u64,
}

pub struct StreamingAsr {
    _ctx: WhisperContext,
    state: WhisperState,
    gate: SpeechGate,
    pending: Vec<f32>,
    audio_offset: f64,
    speech: Vec<f32>,
    hangover: Vec<f32>,
    utt_start: f64,
    utt_end: f64,
    silence_sec: f64,
    language: Option<&'static str>,
    n_threads: usize,
}

impl StreamingAsr {
    pub fn load(model_path: &Path, vad_path: &Path, settings: &Settings) -> Result<Self> {
        let mut gpu_params = WhisperContextParameters::default();
        gpu_params.flash_attn(true);
        let ctx = match WhisperContext::new_with_params(model_path, gpu_params) {
            Ok(ctx) => ctx,
            Err(err) => {
                tracing::warn!(?err, "GPU backend unavailable, falling back to CPU");
                let mut cpu_params = WhisperContextParameters::default();
                cpu_params.use_gpu(false);
                WhisperContext::new_with_params(model_path, cpu_params)
                    .context("加载本地 Whisper 模型失败")?
            }
        };
        let state = ctx.create_state().context("创建 Whisper 推理状态失败")?;
        let gate = SpeechGate::load(vad_path, settings.asr_threads);
        Ok(Self {
            _ctx: ctx,
            state,
            gate,
            pending: Vec::new(),
            audio_offset: 0.0,
            speech: Vec::new(),
            hangover: Vec::new(),
            utt_start: 0.0,
            utt_end: 0.0,
            silence_sec: 0.0,
            language: settings.language.whisper_code(),
            n_threads: settings.asr_threads,
        })
    }

    #[cfg(test)]
    pub fn audio_offset(&self) -> f64 {
        self.audio_offset
    }

    pub fn update_settings(&mut self, settings: &Settings) {
        self.language = settings.language.whisper_code();
        self.n_threads = settings.asr_threads;
    }

    pub fn reset(&mut self) {
        self.pending.clear();
        self.audio_offset = 0.0;
        self.reset_utterance();
    }

    fn reset_utterance(&mut self) {
        self.speech.clear();
        self.hangover.clear();
        self.silence_sec = 0.0;
    }

    /// Accept 48 kHz mono f32 PCM and downsample to 16 kHz without blocking.
    pub fn push(&mut self, chunk: &[f32]) {
        self.pending.reserve(chunk.len() / 3 + 1);
        for triple in chunk.chunks_exact(3) {
            self.pending.push((triple[0] + triple[1] + triple[2]) / 3.0);
        }
    }

    /// Run at most one inference step per 0.5 s hop.
    pub fn step(&mut self, force: bool) -> Result<Option<StepOutput>> {
        if self.pending.len() < HOP_SAMPLES && !force {
            return Ok(None);
        }
        if self.pending.is_empty() {
            return Ok(None);
        }
        let hop: Vec<f32> = self
            .pending
            .drain(..self.pending.len().min(HOP_SAMPLES))
            .collect();
        let hop_sec = hop.len() as f64 / RATE as f64;
        self.audio_offset += hop_sec;

        let mut output = StepOutput {
            committed: None,
            tentative: String::new(),
            latency_ms: 0,
        };

        if !self.gate.is_speech(&hop) {
            self.silence_sec += hop_sec;
            if !self.speech.is_empty() {
                self.hold_hangover(&hop);
            }
            if self.silence_sec >= END_SILENCE_SEC && !self.speech.is_empty() {
                let (seg, ms) = self.finalize_utterance(self.utt_end);
                output.committed = seg;
                output.latency_ms = ms;
                self.reset_utterance();
            }
            return Ok(Some(output));
        }

        if self.speech.is_empty() {
            self.utt_start = self.audio_offset - hop_sec;
            self.utt_end = self.utt_start;
        }
        if !self.hangover.is_empty() {
            self.speech.extend_from_slice(&self.hangover);
            self.hangover.clear();
        }
        self.speech.extend_from_slice(&hop);
        self.utt_end = self.audio_offset;
        self.silence_sec = 0.0;

        if self.speech.len() >= CONTEXT_SAMPLES {
            return self.split_long_utterance(output);
        }
        if self.speech.len() < (RATE as f64 * 0.8) as usize {
            return Ok(Some(output));
        }

        let start = self.speech.len().saturating_sub(CONTEXT_SAMPLES);
        let (hyp, ms) = Self::decode(
            &mut self.state,
            &self.speech[start..],
            self.language,
            self.n_threads,
        );
        output.latency_ms = ms;
        output.tentative = hyp;
        tracing::debug!(text = %output.tentative, latency_ms = ms, "asr hypothesis");
        Ok(Some(output))
    }

    /// Finalize the stream, committing any remaining speech.
    pub fn finish(&mut self) -> Result<Option<Segment>> {
        let end = self.audio_offset;
        let (seg, _) = self.finalize_utterance(end);
        self.reset_utterance();
        Ok(seg)
    }

    /// Split an over-long utterance at its lowest-energy pause rather than
    /// cutting mid-word, then keep the remainder as the next utterance.
    fn split_long_utterance(&mut self, mut output: StepOutput) -> Result<Option<StepOutput>> {
        let len = self.speech.len();
        let from = len
            .saturating_sub((RATE as f64 * 3.0) as usize)
            .max((RATE as f64 * 1.0) as usize);
        let to = len.saturating_sub((RATE as f64 * 0.8) as usize).max(from);
        let win = 2048usize; // 128 ms energy window
        let mut best = to;
        let mut best_energy = f32::MAX;
        let mut pos = from;
        while pos + win <= to {
            let energy: f32 = self.speech[pos..pos + win].iter().map(|s| s * s).sum();
            if energy < best_energy {
                best_energy = energy;
                best = pos + win / 2;
            }
            pos += 512; // 32 ms stride
        }
        let first = self.speech[..best].to_vec();
        let rest = self.speech[best..].to_vec();
        let old_start = self.utt_start;
        let split_sec = old_start + best as f64 / RATE as f64;
        let (text, ms) = Self::decode(&mut self.state, &first, self.language, self.n_threads);
        output.latency_ms = ms;
        tracing::debug!(text = %text, latency_ms = ms, "utterance split");
        if !text.is_empty() && !is_suspicious(&text) {
            output.committed = Some(Segment {
                start_sec: old_start,
                end_sec: split_sec,
                text,
            });
        }
        self.speech = rest;
        self.utt_start = split_sec;
        self.utt_end = self.audio_offset;
        Ok(Some(output))
    }

    fn finalize_utterance(&mut self, end_sec: f64) -> (Option<Segment>, u64) {
        let (text, ms) = Self::decode(&mut self.state, &self.speech, self.language, self.n_threads);
        tracing::debug!(text = %text, latency_ms = ms, "utterance final");
        if text.is_empty() || is_suspicious(&text) {
            return (None, ms);
        }
        (
            Some(Segment {
                start_sec: self.utt_start,
                end_sec: end_sec.max(self.utt_start),
                text,
            }),
            ms,
        )
    }

    fn decode(
        state: &mut WhisperState,
        audio: &[f32],
        language: Option<&'static str>,
        n_threads: usize,
    ) -> (String, u64) {
        let mut params = FullParams::new(SamplingStrategy::Greedy { best_of: 1 });
        params.set_language(language);
        params.set_n_threads(n_threads as i32);
        // 512 mel frames (~5.12 s per encoder pass) covers an 11 s window in
        // two passes (~400 ms on Apple Silicon) without 30 s encoder overhead.
        params.set_audio_ctx(AUDIO_CTX);
        params.set_single_segment(true);
        params.set_no_timestamps(true);
        params.set_no_context(true);
        params.set_suppress_nst(true);
        params.set_temperature(0.0);
        params.set_temperature_inc(0.0);
        params.set_print_progress(false);
        params.set_print_realtime(false);
        params.set_print_timestamps(false);
        params.set_print_special(false);

        let t = Instant::now();
        let result = state
            .full(params, audio)
            .and_then(|_| {
                let mut text = String::new();
                for i in 0..state.full_n_segments() {
                    if let Some(seg) = state.get_segment(i) {
                        text.push_str(&seg.to_str_lossy()?);
                    }
                }
                Ok(text.trim().to_string())
            })
            .unwrap_or_else(|err| {
                tracing::warn!(?err, "Whisper 推理失败");
                String::new()
            });
        (result, t.elapsed().as_millis() as u64)
    }

    fn hold_hangover(&mut self, samples: &[f32]) {
        self.hangover.extend_from_slice(samples);
        if self.hangover.len() > HANGOVER_SAMPLES {
            let drain = self.hangover.len() - HANGOVER_SAMPLES;
            self.hangover.drain(..drain);
        }
    }
}
