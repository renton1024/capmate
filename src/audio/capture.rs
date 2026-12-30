//! Zero-config audio capture: automatically follows the OS default microphone
//! and default speaker output, mixing both into a single 48 kHz mono PCM stream.

use crate::{
    audio::{AudioChunk, ring::AudioRing},
    config,
    state::EventSink,
};
use anyhow::Result;
use capture_system_or_process_audio::{
    ByteOrder, CapabilityError, CaptureManager, CaptureTarget, Channel, DefaultDeviceMode,
    DitherMode, Format, Layout, MixerConfig, OutputConverterConfig, SampleType, Stop, request,
};
use crossbeam_channel::Sender;
use std::{
    sync::Arc,
    sync::atomic::{AtomicBool, Ordering},
    time::{Duration, Instant},
};

const BLOCK_FRAMES: usize = 960; // 20 ms @ 48 kHz

pub fn desired_format() -> Result<Format> {
    Format::new(
        SampleType::F32,
        ByteOrder::Little,
        config::AUDIO_RATE,
        config::AUDIO_CHANNELS,
        Layout::Known(Arc::from([Channel::Mono])),
    )
    .map_err(|e| anyhow::anyhow!("invalid audio output format: {e:?}"))
}

/// Spawn the audio capture thread. Returns a handle to join on stop.
pub fn spawn(
    sink: EventSink,
    stop: Arc<AtomicBool>,
    ring: AudioRing,
    out: Vec<Sender<AudioChunk>>,
) -> std::thread::JoinHandle<Result<()>> {
    std::thread::Builder::new()
        .name("capmate-audio".into())
        .spawn(move || run(sink, stop, ring, out))
        .expect("spawn audio thread")
}

fn run(
    sink: EventSink,
    stop: Arc<AtomicBool>,
    ring: AudioRing,
    out: Vec<Sender<AudioChunk>>,
) -> Result<()> {
    sink.update(|s| s.status = "正在自动连接麦克风与系统声音…".into());

    let format = desired_format()?;
    let mic = CaptureTarget::microphone(DefaultDeviceMode::Follow);
    let speaker = CaptureTarget::default_output(DefaultDeviceMode::Follow);
    let candidates = [
        (
            vec![mic.clone(), speaker.clone()],
            "录音中 · 麦克风 + 系统声音已自动混音",
        ),
        (vec![speaker], "录音中 · 仅系统声音（麦克风不可用）"),
        (vec![mic], "录音中 · 仅麦克风（系统声音不可用）"),
    ];

    let mut opened = None;
    let mut last_err: Option<CapabilityError> = None;
    for (idx, (targets, label)) in candidates.into_iter().enumerate() {
        if idx > 0 {
            sink.update(|s| s.status = "部分音频源不可用，正在自动降级…".into());
        }
        let req = request(targets)
            .with_mixer_config(MixerConfig {
                silence_on_idle: true,
                ..Default::default()
            })
            .with_output_converter(Some(OutputConverterConfig::new(
                format.clone(),
                DitherMode::Tpdf,
            )));
        match CaptureManager::open(req) {
            Ok(manager) => {
                sink.update(|s| s.status = label.into());
                opened = Some(manager);
                break;
            }
            Err(err) => {
                tracing::warn!(
                    ?err,
                    attempt = idx,
                    "audio capture target combination failed"
                );
                last_err = Some(err);
            }
        }
    }
    let mut manager = match opened {
        Some(m) => m,
        None => match last_err {
            Some(err) => return Err(err.into()),
            None => anyhow::bail!("没有可用的音频采集设备"),
        },
    };

    let mut buf = vec![0u8; BLOCK_FRAMES * 4];
    let mut level_at = Instant::now();
    while !stop.load(Ordering::Relaxed) {
        let res = manager
            .read_into(&mut buf, BLOCK_FRAMES, Duration::from_millis(100))
            .map_err(|e| anyhow::anyhow!("audio read failed: {e:?}"))?;
        let frames = res.frames;
        if frames == 0 {
            continue;
        }
        let bytes = &buf[..frames * 4];
        let pcm: AudioChunk = bytes
            .chunks_exact(4)
            .map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]]))
            .collect();

        ring.push(&pcm);
        for tx in &out {
            if tx
                .send_timeout(pcm.clone(), Duration::from_millis(250))
                .is_err()
            {
                tracing::warn!("audio WAV writer stopped or blocked");
            }
        }

        if level_at.elapsed() >= Duration::from_millis(120) {
            let rms = (pcm.iter().map(|s| s * s).sum::<f32>() / pcm.len().max(1) as f32).sqrt();
            sink.update(|s| s.audio_level = (rms * 4.0).clamp(0.0, 1.0));
            level_at = Instant::now();
        }
    }

    sink.update(|s| s.audio_level = 0.0);
    manager.stop(Stop::Drain);
    let _ = manager.wait_cleanup(Duration::from_secs(2));
    Ok(())
}
