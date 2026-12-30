//! Optional end-to-end ASR evaluation on fixture WAV files.
//!
//! Set `CAPMATE_ASR_EVAL_DIR` to a directory containing `*.wav` files to run
//! this via `cargo test eval_fixtures -- --nocapture`; otherwise it is a no-op.

use crate::{asr::stream::StreamingAsr, config, settings::Settings};
use std::path::Path;

#[test]
fn eval_fixtures() {
    let Ok(dir) = std::env::var("CAPMATE_ASR_EVAL_DIR") else {
        return;
    };
    if std::env::var("CAPMATE_ASR_EVAL_VERBOSE").is_ok() {
        let _ = tracing_subscriber::fmt()
            .with_env_filter("capmate=debug")
            .with_test_writer()
            .try_init();
    }
    let (whisper, vad) = config::ensure_bundled_models().expect("bundled models");
    let settings = Settings::default();
    let mut asr = StreamingAsr::load(&whisper, &vad, &settings).expect("load ASR");
    let mut files: Vec<_> = std::fs::read_dir(&dir)
        .expect("read eval dir")
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|e| e == "wav"))
        .collect();
    files.sort();
    for path in files {
        asr.reset();
        let pcm = read_wav_48k_mono(&path);
        let mut segments: Vec<(f64, f64, String)> = Vec::new();
        for chunk in pcm.chunks(24_000) {
            asr.push(chunk);
            if let Some(out) = asr.step(false).expect("step") {
                if std::env::var("CAPMATE_ASR_EVAL_VERBOSE").is_ok() {
                    println!(
                        "HOP t={:.1} committed={:?} tentative={:?}",
                        asr.audio_offset(),
                        out.committed.as_ref().map(|s| &s.text),
                        out.tentative
                    );
                }
                if let Some(seg) = out.committed {
                    push_segment(&mut segments, seg.start_sec, seg.end_sec, seg.text);
                }
            }
        }
        if let Some(seg) = asr.finish().expect("finish") {
            push_segment(&mut segments, seg.start_sec, seg.end_sec, seg.text);
        }
        let text: String = segments.iter().map(|s| s.2.as_str()).collect();
        println!(
            "EVAL {}: {} segments => {}",
            path.file_name().unwrap_or_default().to_string_lossy(),
            segments.len(),
            text
        );
    }
}

#[test]
fn probe_chunks() {
    use whisper_rs::{FullParams, SamplingStrategy, WhisperContext, WhisperContextParameters};
    let Ok(wav) = std::env::var("CAPMATE_ASR_PROBE_WAV") else {
        return;
    };
    let (whisper, _) = config::ensure_bundled_models().expect("bundled models");
    let mut gpu = WhisperContextParameters::default();
    gpu.flash_attn(true);
    let ctx = WhisperContext::new_with_params(&whisper, gpu).expect("load whisper");
    let pcm48 = read_wav_48k_mono(Path::new(&wav));
    let pcm16: Vec<f32> = pcm48
        .chunks_exact(3)
        .map(|t| (t[0] + t[1] + t[2]) / 3.0)
        .collect();
    let configs: &[(&str, usize, bool, f32, bool)] = &[
        ("8s_ts_fb", 8, false, 0.2, true),
        ("8s_nt_fb", 8, true, 0.2, true),
        ("10s_ts_fb", 10, false, 0.2, true),
        ("10s_nt_fb", 10, true, 0.2, true),
        ("12s_ts_fb", 12, false, 0.2, true),
        ("8s_ts_nofb", 8, false, 0.0, true),
    ];
    for &(label, secs, no_ts, temp_inc, no_ctx) in configs {
        let step = secs * 16_000;
        println!("=== {label} ===");
        for (i, chunk) in pcm16.chunks(step).enumerate() {
            let mut state = ctx.create_state().expect("create state");
            let mut params = FullParams::new(SamplingStrategy::Greedy { best_of: 1 });
            params.set_language(Some("zh"));
            params.set_n_threads(6);
            params.set_audio_ctx(512);
            params.set_single_segment(true);
            params.set_no_timestamps(no_ts);
            params.set_no_context(no_ctx);
            params.set_suppress_nst(true);
            params.set_temperature(0.0);
            params.set_temperature_inc(temp_inc);
            params.set_print_progress(false);
            params.set_print_realtime(false);
            params.set_print_timestamps(false);
            params.set_print_special(false);
            let t = std::time::Instant::now();
            state.full(params, chunk).expect("decode");
            let mut text = String::new();
            for j in 0..state.full_n_segments() {
                if let Some(seg) = state.get_segment(j) {
                    text.push_str(&seg.to_str_lossy().expect("segment text"));
                }
            }
            println!(
                "CHUNK {} {} {}ms => {}",
                i,
                label,
                t.elapsed().as_millis(),
                text.trim()
            );
        }
    }
}

#[test]
fn probe_vad() {
    use crate::{asr::vad::SpeechGate, config};
    let Ok(dir) = std::env::var("CAPMATE_ASR_EVAL_DIR") else {
        return;
    };
    let (_, vad_path) = config::ensure_bundled_models().expect("bundled models");
    let mut files: Vec<_> = std::fs::read_dir(&dir)
        .expect("read eval dir")
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|e| e == "wav"))
        .collect();
    files.sort();
    for path in files {
        let mut gate = SpeechGate::load(&vad_path, 4);
        let pcm = read_wav_48k_mono(&path);
        let mut hits = 0;
        let mut max_prob = 0.0_f32;
        for chunk in pcm.chunks(24_000) {
            let hop16: Vec<f32> = chunk
                .chunks_exact(3)
                .map(|t| (t[0] + t[1] + t[2]) / 3.0)
                .collect();
            let (mp, _, _) = gate.diagnostics(&hop16);
            max_prob = max_prob.max(mp);
            if gate.is_speech(&hop16) {
                hits += 1;
            }
        }
        println!(
            "VAD {}: speech_hops={} max_prob={:.3}",
            path.file_name().unwrap_or_default().to_string_lossy(),
            hits,
            max_prob
        );
    }
}

#[test]
fn probe_decode() {
    use whisper_rs::{FullParams, SamplingStrategy, WhisperContext, WhisperContextParameters};
    let Ok(dir) = std::env::var("CAPMATE_ASR_EVAL_DIR") else {
        return;
    };
    let (whisper, _) = config::ensure_bundled_models().expect("bundled models");
    let mut gpu = WhisperContextParameters::default();
    gpu.flash_attn(true);
    let ctx = WhisperContext::new_with_params(&whisper, gpu).expect("load whisper");
    let mut files: Vec<_> = std::fs::read_dir(&dir)
        .expect("read eval dir")
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|e| e == "wav"))
        .collect();
    files.sort();
    let configs: &[(&str, i32, bool, f32)] = &[
        ("cur512_ts_fb", 512, false, 0.2),
        ("512_nt", 512, true, 0.0),
        ("1024_nt", 1024, true, 0.0),
        ("1500_nt", 1500, true, 0.0),
        ("1024_nt_nc", 1024, true, 0.0),
    ];
    for path in files {
        let pcm48 = read_wav_48k_mono(&path);
        let pcm16: Vec<f32> = pcm48
            .chunks_exact(3)
            .map(|t| (t[0] + t[1] + t[2]) / 3.0)
            .collect();
        for &(label, audio_ctx, no_timestamps, temp_inc) in configs {
            let mut state = ctx.create_state().expect("create state");
            let mut params = FullParams::new(SamplingStrategy::Greedy { best_of: 1 });
            params.set_language(Some("zh"));
            params.set_n_threads(6);
            params.set_audio_ctx(audio_ctx);
            params.set_single_segment(true);
            params.set_no_timestamps(no_timestamps);
            params.set_no_context(label.ends_with("_nc"));
            params.set_temperature(0.0);
            params.set_temperature_inc(temp_inc);
            params.set_print_progress(false);
            params.set_print_realtime(false);
            params.set_print_timestamps(false);
            params.set_print_special(false);
            let start = std::time::Instant::now();
            state.full(params, &pcm16).expect("decode");
            let ms = start.elapsed().as_millis();
            let mut text = String::new();
            for i in 0..state.full_n_segments() {
                if let Some(seg) = state.get_segment(i) {
                    text.push_str(&seg.to_str_lossy().expect("segment text"));
                }
            }
            println!(
                "PROBE {} {} {}ms => {}",
                path.file_name().unwrap_or_default().to_string_lossy(),
                label,
                ms,
                text.trim()
            );
        }
    }
}

fn push_segment(segments: &mut Vec<(f64, f64, String)>, start: f64, end: f64, text: String) {
    let existing: String = segments.iter().map(|s| s.2.as_str()).collect();
    let text = crate::asr::align::dedupe_overlap(&existing, &text);
    if text.trim().is_empty() {
        return;
    }
    if let Some(last) = segments.last_mut().filter(|last| start - last.1 < 0.8) {
        last.1 = end.max(last.1);
        last.2.push_str(&text);
    } else {
        segments.push((start, end, text));
    }
}

fn read_wav_48k_mono(path: &Path) -> Vec<f32> {
    let out = std::process::Command::new(config::ffmpeg_path())
        .args([
            "-v",
            "error",
            "-i",
            path.to_str().unwrap(),
            "-f",
            "f32le",
            "-ac",
            "1",
            "-ar",
            "48000",
            "pipe:1",
        ])
        .output()
        .expect("decode wav");
    assert!(out.status.success(), "ffmpeg decode failed");
    out.stdout
        .chunks_exact(4)
        .map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]]))
        .collect()
}
