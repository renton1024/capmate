//! Optional end-to-end ASR evaluation on fixture WAV files.
//!
//! Set `CAPMATE_ASR_EVAL_DIR` to a directory containing `*.wav` files to run
//! this via `cargo test eval_fixtures -- --nocapture`; otherwise it is a no-op.

use crate::{asr::stream::StreamingAsr, config, settings::Settings};
use crispasr::Session;
use std::{path::Path, time::Instant};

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
    let (asr_model, vad) = config::ensure_bundled_models().expect("bundled models");
    let settings = Settings::default();
    let mut asr = StreamingAsr::load(&asr_model, &vad, &settings).expect("load ASR");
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
    let Ok(wav) = std::env::var("CAPMATE_ASR_PROBE_WAV") else {
        return;
    };
    let (model, _) = config::ensure_bundled_models().expect("bundled models");
    let session = Session::open_with_backend(&model.to_string_lossy(), config::ASR_BACKEND, 6)
        .expect("load Qwen3-ASR");
    let pcm48 = read_wav_48k_mono(Path::new(&wav));
    let pcm16: Vec<f32> = pcm48
        .chunks_exact(3)
        .map(|t| (t[0] + t[1] + t[2]) / 3.0)
        .collect();
    for secs in [4, 8, 11, 16] {
        let step = secs * 16_000;
        println!("=== {secs}s window ===");
        for (i, chunk) in pcm16.chunks(step).enumerate() {
            let t = Instant::now();
            let text = session
                .transcribe_with_language(chunk, Some("zh"))
                .map(|segs| {
                    segs.iter()
                        .map(|s| s.text.trim())
                        .filter(|s| !s.is_empty())
                        .collect::<Vec<_>>()
                        .join("")
                })
                .unwrap_or_else(|err| format!("ERR: {err}"));
            println!(
                "CHUNK {} {}s {}ms => {}",
                i,
                secs,
                t.elapsed().as_millis(),
                text
            );
        }
    }
}

#[test]
fn probe_vad() {
    use crate::asr::vad::SpeechGate;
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
    let Ok(dir) = std::env::var("CAPMATE_ASR_EVAL_DIR") else {
        return;
    };
    let (model, _) = config::ensure_bundled_models().expect("bundled models");
    let session = Session::open_with_backend(&model.to_string_lossy(), config::ASR_BACKEND, 6)
        .expect("load Qwen3-ASR");
    let mut files: Vec<_> = std::fs::read_dir(&dir)
        .expect("read eval dir")
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|e| e == "wav"))
        .collect();
    files.sort();
    for path in files {
        let pcm48 = read_wav_48k_mono(&path);
        let pcm16: Vec<f32> = pcm48
            .chunks_exact(3)
            .map(|t| (t[0] + t[1] + t[2]) / 3.0)
            .collect();
        let start = Instant::now();
        let text = session
            .transcribe_with_language(&pcm16, Some("zh"))
            .map(|segs| {
                segs.iter()
                    .map(|s| s.text.trim())
                    .filter(|s| !s.is_empty())
                    .collect::<Vec<_>>()
                    .join("")
            })
            .unwrap_or_else(|err| format!("ERR: {err}"));
        println!(
            "PROBE {} {}ms => {}",
            path.file_name().unwrap_or_default().to_string_lossy(),
            start.elapsed().as_millis(),
            text
        );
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
