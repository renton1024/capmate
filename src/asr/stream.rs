//! Utterance-scoped streaming ASR on top of CrispASR's Qwen3-ASR-1.7B backend.
//!
//! Qwen3-ASR is an audio-encoder + Qwen3 LLM speech recogniser trained on long
//! audio windows; feeding isolated 2-3 s slices produces unstable hypotheses
//! and drops characters. Instead:
//! * Silero VAD decides when an utterance starts and ends, while every frame
//!   inside an utterance is kept (including short pauses and soft syllables)
//!   so streaming never swallows words.
//! * Every 0.5 s hop decodes the growing utterance (up to 10 s trailing
//!   context) and publishes the current hypothesis as the live subtitle.
//! * Only the authoritative decode at a natural pause or end of speech is
//!   committed to the transcript. Live drafts never enter saved text, so
//!   there is no draft/final duplication or character loss.

use crate::{
    asr::{hallucination::is_suspicious, vad::SpeechGate},
    settings::Settings,
    state::Segment,
};
use anyhow::{Result, anyhow};
use crispasr::Session;
use std::{path::Path, time::Instant};

const RATE: u32 = 16_000;
const HOP_SEC: f64 = 0.5;
const HOP_SAMPLES: usize = (RATE as f64 * HOP_SEC) as usize;
const CONTEXT_SEC: f64 = 10.0;
const CONTEXT_SAMPLES: usize = (RATE as f64 * CONTEXT_SEC) as usize;
/// End an utterance once VAD has seen this much continuous non-speech.
const END_SILENCE_SEC: f64 = 0.7;
/// Keep a short tail of non-speech audio at the end of an utterance so the
/// model sees the natural decay of the last syllable.
const TAIL_SILENCE_SEC: f64 = 0.35;
/// Audio kept just before speech starts, to protect leading consonants.
const PRE_ROLL_SAMPLES: usize = (RATE as f64 * 0.45) as usize;
/// Only split utterances that run well past the decode context; shorter ones
/// are decoded as a whole at their natural pause, avoiding boundary artifacts.
const SPLIT_SEC: f64 = 13.0;
const SPLIT_SAMPLES: usize = (RATE as f64 * SPLIT_SEC) as usize;
/// Short silence padding appended to the first half of a split so the model
/// does not hallucinate a cut-off final syllable.
const SPLIT_PAD_SAMPLES: usize = (RATE as f64 * 0.25) as usize;
const MAX_NEW_TOKENS: i32 = 160;

pub struct StepOutput {
    /// Authoritative subtitle segment, emitted only at utterance boundaries.
    pub committed: Option<Segment>,
    /// Full current hypothesis for the live overlay.
    pub tentative: String,
    pub latency_ms: u64,
}

pub struct StreamingAsr {
    session: Session,
    gate: SpeechGate,
    pending: Vec<f32>,
    audio_offset: f64,
    pre_roll: Vec<f32>,
    speech: Vec<f32>,
    active: bool,
    utt_start: f64,
    utt_end: f64,
    non_speech_sec: f64,
    language: Option<&'static str>,
}

impl StreamingAsr {
    #[cfg(test)]
    pub fn load(model_path: &Path, vad_path: &Path, settings: &Settings) -> Result<Self> {
        Self::load_with_progress(model_path, vad_path, settings, |_, _| {})
    }

    /// Load the bundled model and report real startup phases to the splash UI.
    pub fn load_with_progress(
        model_path: &Path,
        vad_path: &Path,
        settings: &Settings,
        mut on_progress: impl FnMut(&str, f32),
    ) -> Result<Self> {
        on_progress("正在初始化本地推理引擎…", 0.30);
        let path = model_path.to_string_lossy();
        let session = Session::open_with_backend(
            &path,
            crate::config::ASR_BACKEND,
            settings.asr_threads as i32,
        )
        .or_else(|err| {
            tracing::warn!(?err, "explicit Qwen3 backend failed, trying auto-detect");
            Session::open(&path)
        })
        .map_err(|err| anyhow!("加载本地 Qwen3-ASR-1.7B 模型失败：{err}"))?;
        on_progress("正在加载语音活动检测 (Silero VAD)…", 0.74);
        session
            .set_max_new_tokens(MAX_NEW_TOKENS)
            .map_err(|err| anyhow!("设置 Qwen3-ASR 生成长度失败：{err}"))?;
        // Warm up the Metal / CUDA / CPU kernels before recording starts.
        // Otherwise the first inference on the first recording can stall for
        // seconds and drop the opening words of what the user says.
        on_progress("正在预热推理内核…", 0.88);
        let _ = Self::decode(
            &session,
            &[0.0_f32; 8_000],
            settings.language.whisper_code(),
        );
        let gate = SpeechGate::load(vad_path, settings.asr_threads);
        on_progress("本地模型已就绪", 0.98);
        Ok(Self {
            session,
            gate,
            pending: Vec::new(),
            audio_offset: 0.0,
            pre_roll: Vec::new(),
            speech: Vec::new(),
            active: false,
            utt_start: 0.0,
            utt_end: 0.0,
            non_speech_sec: 0.0,
            language: settings.language.whisper_code(),
        })
    }

    #[cfg(test)]
    pub fn audio_offset(&self) -> f64 {
        self.audio_offset
    }

    pub fn update_settings(&mut self, settings: &Settings) {
        self.language = settings.language.whisper_code();
    }

    pub fn reset(&mut self) {
        self.pending.clear();
        self.audio_offset = 0.0;
        self.reset_utterance();
    }

    fn reset_utterance(&mut self) {
        self.pre_roll.clear();
        self.speech.clear();
        self.active = false;
        self.non_speech_sec = 0.0;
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

        let stats = self.gate.analyze(&hop);
        if stats.has_speech() {
            if !self.active {
                self.active = true;
                self.utt_start =
                    self.audio_offset - hop_sec - self.pre_roll.len() as f64 / RATE as f64;
                self.utt_end = self.utt_start;
                // Pre-roll protects leading consonants that VAD only confirms
                // once the following vowel arrives.
                self.speech.extend_from_slice(&self.pre_roll);
                self.pre_roll.clear();
            }
            self.speech.extend_from_slice(&hop);
            self.utt_end = self.audio_offset;
            self.non_speech_sec = 0.0;
        } else {
            self.non_speech_sec += hop_sec;
            if self.active {
                // Keep intra-utterance pause audio so no syllable is dropped;
                // trim only long absolute silence at the tail.
                if !stats.is_silent() || self.non_speech_sec < TAIL_SILENCE_SEC {
                    self.speech.extend_from_slice(&hop);
                }
                if self.non_speech_sec >= END_SILENCE_SEC {
                    let (seg, ms) = self.finalize_utterance(self.utt_end);
                    output.committed = seg;
                    output.latency_ms = ms;
                    self.reset_utterance();
                    return Ok(Some(output));
                }
            } else {
                self.pre_roll.extend_from_slice(&hop);
                if self.pre_roll.len() > PRE_ROLL_SAMPLES {
                    let drain = self.pre_roll.len() - PRE_ROLL_SAMPLES;
                    self.pre_roll.drain(..drain);
                }
                return Ok(Some(output));
            }
        }

        if self.speech.len() >= SPLIT_SAMPLES {
            return self.split_long_utterance(output);
        }
        if self.speech.len() < (RATE as f64 * 0.8) as usize {
            return Ok(Some(output));
        }

        let start = self.speech.len().saturating_sub(CONTEXT_SAMPLES);
        let (hyp, ms) = Self::decode(&self.session, &self.speech[start..], self.language);
        output.latency_ms = ms;
        // Probe hypotheses are decoded every 0.5 s and are the most likely
        // place for a repetition loop to leak into the overlay.
        if !is_suspicious(&hyp) {
            output.tentative = hyp;
        }
        tracing::debug!(text = %output.tentative, latency_ms = ms, "asr hypothesis");
        Ok(Some(output))
    }

    /// Finalize the stream, committing any remaining speech.
    pub fn finish(&mut self) -> Result<Option<Segment>> {
        let end = self.utt_end.max(self.audio_offset - self.non_speech_sec);
        let (seg, _) = self.finalize_utterance(end);
        self.reset_utterance();
        Ok(seg)
    }

    /// Split an over-long utterance at its lowest-energy pause rather than
    /// cutting mid-word, keeping an overlap so the continuation has full
    /// context at the boundary.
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
        let mut first = self.speech[..best].to_vec();
        first.resize(first.len() + SPLIT_PAD_SAMPLES, 0.0);
        let rest = self.speech[best..].to_vec();
        let old_start = self.utt_start;
        let split_sec = old_start + best as f64 / RATE as f64;
        let (text, ms) = Self::decode(&self.session, &first, self.language);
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
        // Commit the whole utterance rather than a trailing window: truncating
        // the beginning here is a direct cause of missing words.
        let (text, ms) = Self::decode(&self.session, &self.speech, self.language);
        tracing::debug!(text = %text, latency_ms = ms, "utterance final");
        if text.is_empty() || is_suspicious(&text) {
            return (None, ms);
        }
        (
            Some(Segment {
                start_sec: self.utt_start.max(0.0),
                end_sec: end_sec.max(self.utt_start),
                text,
            }),
            ms,
        )
    }

    fn decode(session: &Session, audio: &[f32], language: Option<&'static str>) -> (String, u64) {
        let t = Instant::now();
        let result = session
            .transcribe_with_language(audio, language)
            .map(|segments| {
                segments
                    .iter()
                    .map(|s| s.text.trim())
                    .filter(|s| !s.is_empty())
                    .collect::<Vec<_>>()
                    .join("")
            })
            .unwrap_or_else(|err| {
                tracing::warn!(?err, "Qwen3-ASR 推理失败");
                String::new()
            });
        (result, t.elapsed().as_millis() as u64)
    }
}
