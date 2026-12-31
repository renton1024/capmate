//! Silero VAD speech gate using the whisper.cpp-compatible VAD C API exported
//! by the bundled CrispASR runtime.
//!
//! A plain RMS threshold cannot tell speech apart from music, system sounds,
//! keyboard clicks or fan noise — the ASR model then hallucinates captions for
//! them. This gate uses the pre-bundled `ggml-silero-v5.1.2.bin` to detect
//! speech frames inside each 0.5 s hop, so short pauses inside a sentence do
//! not discard words while music and noise still never reach the model.

use std::{
    ffi::{c_char, c_float, c_int, c_void},
    path::Path,
};

/// Mirrors `struct whisper_vad_context_params` in `include/crispasr.h`.
#[repr(C)]
struct VadContextParams {
    n_threads: c_int,
    use_gpu: bool,
    gpu_device: c_int,
}

unsafe extern "C" {
    fn whisper_vad_default_context_params() -> VadContextParams;
    fn whisper_vad_init_from_file_with_params(
        path_model: *const c_char,
        params: VadContextParams,
    ) -> *mut c_void;
    fn whisper_vad_detect_speech(
        vctx: *mut c_void,
        samples: *const c_float,
        n_samples: c_int,
    ) -> bool;
    fn whisper_vad_n_probs(vctx: *mut c_void) -> c_int;
    fn whisper_vad_probs(vctx: *mut c_void) -> *mut c_float;
    fn whisper_vad_free(vctx: *mut c_void);
}

/// Silero VAD operates on 512-sample frames at 16 kHz (32 ms each).
const FRAME_SAMPLES: usize = 512;
const PROB_THRESHOLD: f32 = 0.65;
const MIN_CONSECUTIVE_FRAMES: usize = 3; // >= 96 ms of continuous speech
const MIN_SPEECH_RATIO: f32 = 0.12; // >= 12 % of the hop must be speech
const ABSOLUTE_SILENCE_RMS: f32 = 0.002;
const FALLBACK_SPEECH_RMS: f32 = 0.02;

/// Frame-level speech statistics for one audio hop.
#[derive(Clone, Copy, Debug)]
pub struct VadStats {
    pub speech_frames: usize,
    pub total_frames: usize,
    pub max_run: usize,
    pub rms: f32,
}

impl VadStats {
    pub fn has_speech(&self) -> bool {
        self.max_run >= MIN_CONSECUTIVE_FRAMES
            && self.speech_frames as f32 / self.total_frames.max(1) as f32 >= MIN_SPEECH_RATIO
    }

    pub fn is_silent(&self) -> bool {
        self.rms < ABSOLUTE_SILENCE_RMS
    }
}

pub struct SpeechGate {
    vad: Option<*mut c_void>,
}

impl Drop for SpeechGate {
    fn drop(&mut self) {
        if let Some(vad) = self.vad.take() {
            unsafe { whisper_vad_free(vad) };
        }
    }
}

impl SpeechGate {
    /// Load the bundled Silero VAD model. Falls back to a conservative RMS
    /// gate if the model cannot be initialised on this machine.
    pub fn load(model_path: &Path, n_threads: usize) -> Self {
        let Ok(path) = std::ffi::CString::new(model_path.to_string_lossy().as_bytes()) else {
            return Self { vad: None };
        };
        let mut params = unsafe { whisper_vad_default_context_params() };
        params.n_threads = n_threads.min(4) as c_int;
        params.use_gpu = false;
        let vad = unsafe { whisper_vad_init_from_file_with_params(path.as_ptr(), params) };
        if vad.is_null() {
            tracing::warn!("Silero VAD unavailable, falling back to RMS gate");
            Self { vad: None }
        } else {
            Self { vad: Some(vad) }
        }
    }

    /// Frame-level speech statistics for a 16 kHz mono hop.
    pub fn analyze(&mut self, samples_16k: &[f32]) -> VadStats {
        let rms = (samples_16k.iter().map(|s| s * s).sum::<f32>()
            / samples_16k.len().max(1) as f32)
            .sqrt();
        let Some(vad) = self.vad else {
            let speech = rms >= FALLBACK_SPEECH_RMS;
            let total = samples_16k.len() / FRAME_SAMPLES;
            return VadStats {
                speech_frames: if speech { total } else { 0 },
                total_frames: total,
                max_run: if speech { total } else { 0 },
                rms,
            };
        };
        if samples_16k.len() < FRAME_SAMPLES || rms < ABSOLUTE_SILENCE_RMS {
            return VadStats {
                speech_frames: 0,
                total_frames: samples_16k.len() / FRAME_SAMPLES,
                max_run: 0,
                rms,
            };
        }
        if !unsafe {
            whisper_vad_detect_speech(vad, samples_16k.as_ptr(), samples_16k.len() as c_int)
        } {
            return VadStats {
                speech_frames: 0,
                total_frames: samples_16k.len() / FRAME_SAMPLES,
                max_run: 0,
                rms,
            };
        }
        let n = unsafe { whisper_vad_n_probs(vad) };
        if n <= 0 {
            return VadStats {
                speech_frames: 0,
                total_frames: 0,
                max_run: 0,
                rms,
            };
        }
        let probs = unsafe { std::slice::from_raw_parts(whisper_vad_probs(vad), n as usize) };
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
        VadStats {
            speech_frames,
            total_frames: probs.len(),
            max_run,
            rms,
        }
    }

    /// Decide whether a 16 kHz mono hop contains genuine speech.
    #[cfg(test)]
    pub fn is_speech(&mut self, samples_16k: &[f32]) -> bool {
        self.analyze(samples_16k).has_speech()
    }

    /// Frame probability statistics for diagnostic evaluation.
    #[cfg(test)]
    pub fn diagnostics(&mut self, samples_16k: &[f32]) -> (f32, f32, usize) {
        let Some(vad) = self.vad else {
            return (0.0, 0.0, 0);
        };
        let ok = unsafe {
            whisper_vad_detect_speech(vad, samples_16k.as_ptr(), samples_16k.len() as c_int)
        };
        if !ok {
            return (0.0, 0.0, 0);
        }
        let n = unsafe { whisper_vad_n_probs(vad) };
        if n <= 0 {
            return (0.0, 0.0, 0);
        }
        let probs = unsafe { std::slice::from_raw_parts(whisper_vad_probs(vad), n as usize) };
        let max = probs.iter().copied().fold(0.0_f32, f32::max);
        let ratio =
            probs.iter().filter(|&&p| p >= PROB_THRESHOLD).count() as f32 / probs.len() as f32;
        (max, ratio, probs.len())
    }
}
