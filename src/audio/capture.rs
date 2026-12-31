//! Zero-config audio capture: automatically follows the OS default microphone
//! and default speaker output, mixing the selected inputs into one 48 kHz mono PCM stream.

use crate::{
    audio::{AudioChunk, ring::AudioRing},
    config,
    settings::AudioSourceMode,
    state::EventSink,
};
use anyhow::{Context, Result};
use capture_system_or_process_audio::{
    ByteOrder, CapabilityError, CaptureManager, CaptureTarget, Channel, DefaultDeviceMode,
    DitherMode, Format, Layout, MixerConfig, OutputConverterConfig, SampleType, Stop, request,
    request_permissions,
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
    mode: AudioSourceMode,
) -> std::thread::JoinHandle<Result<()>> {
    std::thread::Builder::new()
        .name("capmate-audio".into())
        .spawn(move || run(sink, stop, ring, out, mode))
        .expect("spawn audio thread")
}

fn run(
    sink: EventSink,
    stop: Arc<AtomicBool>,
    ring: AudioRing,
    out: Vec<Sender<AudioChunk>>,
    mode: AudioSourceMode,
) -> Result<()> {
    let connecting = match mode {
        AudioSourceMode::All => "正在自动连接麦克风与系统声音…",
        AudioSourceMode::SystemOnly => "正在连接系统播放声音…",
        AudioSourceMode::MicOnly => "正在连接麦克风…",
    };
    sink.update(|s| {
        s.status = connecting.into();
        s.notice = None;
    });

    let format = desired_format()?;
    let mic = CaptureTarget::microphone(DefaultDeviceMode::Follow);
    let speaker = CaptureTarget::default_output(DefaultDeviceMode::Follow);
    // In All mode we still degrade gracefully if one of the two inputs is
    // unavailable. In exclusive modes we never silently switch to the other
    // input, because that would violate the user's explicit choice.
    let candidates: Vec<(Vec<CaptureTarget>, &'static str)> = match mode {
        AudioSourceMode::All => vec![
            (
                vec![mic.clone(), speaker.clone()],
                "录音中 · 麦克风 + 系统声音已自动混音",
            ),
            (vec![speaker], "录音中 · 仅系统声音（麦克风不可用）"),
            (vec![mic], "录音中 · 仅麦克风（系统声音不可用）"),
        ],
        AudioSourceMode::SystemOnly => {
            vec![(vec![speaker], "录音中 · 仅系统播放声音")]
        }
        AudioSourceMode::MicOnly => vec![(vec![mic], "录音中 · 仅麦克风")],
    };

    let mut opened = None;
    let mut first_err: Option<CapabilityError> = None;
    let mut requested_permission = false;
    for attempt in 0..2 {
        for (idx, (targets, label)) in candidates.iter().enumerate() {
            if idx > 0 {
                sink.update(|s| s.status = "部分音频源不可用，正在自动降级…".into());
            }
            let req = request(targets.clone())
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
                    sink.update(|s| {
                        s.status = (*label).into();
                        s.notice = degradation_notice(mode, idx, first_err.as_ref());
                    });
                    opened = Some(manager);
                    break;
                }
                Err(err) => {
                    tracing::warn!(
                        ?err,
                        attempt,
                        idx,
                        "audio capture target combination failed"
                    );
                    if first_err.is_none() {
                        first_err = Some(err);
                    }
                }
            }
        }
        if opened.is_some() || requested_permission || stop.load(Ordering::Relaxed) {
            break;
        }
        // On macOS 14.2+, a newly signed/rebuilt app may need a one-time
        // system-audio tap authorization. Ask the OS once, then retry.
        if matches!(first_err, Some(CapabilityError::PermissionDenied))
            && mode != AudioSourceMode::MicOnly
        {
            requested_permission = true;
            sink.update(|s| {
                s.status = "正在等待系统音频录制授权…".into();
            });
            if let Err(err) = request_permissions(
                &[CaptureTarget::default_output(DefaultDeviceMode::Follow)],
                Duration::from_secs(20),
            ) {
                tracing::warn!(?err, "system audio permission request failed");
            }
        } else {
            break;
        }
    }
    let mut manager = match opened {
        Some(m) => m,
        None => match first_err {
            Some(err) => {
                return Err(err).context(match mode {
                    AudioSourceMode::All => "没有可用的音频采集设备",
                    AudioSourceMode::SystemOnly => "无法采集系统播放声音，请确认系统音频输出可用",
                    AudioSourceMode::MicOnly => "无法采集麦克风，请检查麦克风权限与设备",
                });
            }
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

/// Surface an actionable hint whenever automatic degradation drops one of the
/// two inputs. Permission denial cannot be resolved automatically, so the user
/// needs to know which OS privacy setting to enable.
fn degradation_notice(
    mode: AudioSourceMode,
    opened_idx: usize,
    first_err: Option<&CapabilityError>,
) -> Option<String> {
    if mode != AudioSourceMode::All || opened_idx == 0 {
        return None;
    }
    let denied = matches!(first_err, Some(CapabilityError::PermissionDenied));
    let missing = if opened_idx == 1 {
        "系统播放声音"
    } else {
        "麦克风"
    };
    let hint = if denied {
        #[cfg(target_os = "macos")]
        {
            "请在「系统设置 → 隐私与安全性 → 屏幕与系统音频录制」中允许 Capmate，然后重新打开应用。"
        }
        #[cfg(target_os = "windows")]
        {
            "请检查 Windows 隐私设置中的应用音频与麦克风权限。"
        }
        #[cfg(target_os = "linux")]
        {
            "请检查 PipeWire / PulseAudio 的音频采集权限与默认设备。"
        }
    } else {
        "请检查系统音频输出设备与默认设备设置。"
    };
    Some(format!("{missing}采集不可用，当前仅录制另一路声音。{hint}"))
}
