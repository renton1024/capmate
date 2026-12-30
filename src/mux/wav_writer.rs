//! Write the automatically mixed 48 kHz mono PCM stream to a 16-bit WAV file.

use crate::{audio::AudioChunk, config};
use anyhow::{Context, Result};
use crossbeam_channel::Receiver;
use hound::{SampleFormat, WavSpec, WavWriter};
use std::{
    path::{Path, PathBuf},
    thread::JoinHandle,
};

pub fn spawn(output: PathBuf, audio: Receiver<AudioChunk>) -> JoinHandle<Result<PathBuf>> {
    std::thread::Builder::new()
        .name("capmate-wav-writer".into())
        .spawn(move || run(&output, audio))
        .expect("spawn wav writer thread")
}

fn run(output: &Path, audio: Receiver<AudioChunk>) -> Result<PathBuf> {
    let spec = WavSpec {
        channels: config::AUDIO_CHANNELS,
        sample_rate: config::AUDIO_RATE,
        bits_per_sample: 16,
        sample_format: SampleFormat::Int,
    };
    let mut writer = WavWriter::create(output, spec).context("创建 WAV 音频文件失败")?;
    while let Ok(chunk) = audio.recv() {
        for sample in chunk {
            let clamped = sample.clamp(-1.0, 1.0);
            writer.write_sample((clamped * i16::MAX as f32) as i16)?;
        }
    }
    writer.finalize()?;
    Ok(output.to_path_buf())
}
