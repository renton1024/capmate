//! Automatic microphone + system-output capture and mixing.

pub mod capture;
pub mod ring;

/// Mono 48 kHz f32 PCM, from the built-in mixer of
/// `capture-system-or-process-audio`.
pub type AudioChunk = Vec<f32>;
