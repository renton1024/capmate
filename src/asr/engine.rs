//! Dedicated ASR thread: loads the bundled Qwen3-ASR-1.7B model once, then
//! consumes 0.5-second audio hops from `AudioRing` and publishes live subtitles.

use crate::{
    asr::{
        AsrCommand,
        align::{dedupe_overlap, is_duplicate_line},
        hallucination::is_suspicious,
        stream::StreamingAsr,
        subtitle_queue::SubtitleQueue,
    },
    audio::ring::AudioRing,
    config,
    state::{EventSink, Segment},
    transcript::TranscriptStore,
};
use anyhow::Result;
use crossbeam_channel::Receiver;
use std::{
    path::PathBuf,
    time::{Duration, Instant},
};

const HOP_48K: usize = 24_000; // 0.5 s @ 48 kHz
/// Keep the last subtitle visible after speech stops so short pauses never
/// make the overlay blink out from under the user's eyes.
#[cfg(test)]
const SUBTITLE_HOLD: Duration = crate::asr::subtitle_queue::IDLE_HOLD;

pub fn spawn(
    sink: EventSink,
    commands: Receiver<AsrCommand>,
    store: TranscriptStore,
    ring: AudioRing,
) {
    std::thread::Builder::new()
        .name("capmate-asr".into())
        .spawn(move || {
            if let Err(err) = run(sink, commands, store, ring) {
                tracing::error!(?err, "ASR engine stopped");
            }
        })
        .expect("spawn ASR thread");
}

fn run(
    sink: EventSink,
    commands: Receiver<AsrCommand>,
    store: TranscriptStore,
    ring: AudioRing,
) -> Result<()> {
    sink.update(|s| {
        s.status = "正在加载本地 Qwen3-ASR-1.7B…".into();
        s.loading_status = "正在检查随应用打包的本地模型…".into();
        s.loading_progress = 0.12;
    });
    let (asr_path, vad_path) = match config::ensure_bundled_models() {
        Ok(paths) => paths,
        Err(err) => {
            tracing::error!(?err, "bundled models missing");
            sink.update(|s| {
                s.model_error = Some(format!("{err:#}"));
                s.loading = false;
                s.loading_status = "模型资源缺失".into();
                s.status = "模型加载失败".into();
            });
            // Still run the loop so Shutdown is honored and the app can quit.
            let mut engine = AsrEngine {
                asr: None,
                store,
                sink: sink.clone(),
                transcript_stem: None,
                active: false,
                current_line: String::new(),
                ring,
                subtitles: SubtitleQueue::default(),
            };
            return run_idle_loop(&mut engine, commands);
        }
    };
    let initial_settings = sink.settings();
    let asr = match StreamingAsr::load_with_progress(
        &asr_path,
        &vad_path,
        &initial_settings,
        |status, progress| {
            sink.update(|s| {
                s.loading_status = status.into();
                s.loading_progress = progress;
                s.status = status.into();
            });
        },
    ) {
        Ok(asr) => {
            sink.update(|s| {
                s.model_ready = true;
                s.loading = false;
                s.loading_progress = 1.0;
                s.loading_status = "就绪".into();
                s.status = "本地模型已就绪 · 待命".into();
            });
            Some(asr)
        }
        Err(err) => {
            tracing::error!(?err, "failed to load Qwen3-ASR-1.7B model");
            sink.update(|s| {
                s.model_error = Some(format!("{err:#}"));
                s.loading = false;
                s.loading_status = "加载失败".into();
                s.status = "模型加载失败".into();
            });
            None
        }
    };

    let mut engine = AsrEngine {
        asr,
        store,
        sink: sink.clone(),
        transcript_stem: None,
        active: false,
        current_line: String::new(),
        ring,
        subtitles: SubtitleQueue::default(),
    };

    run_idle_loop(&mut engine, commands)
}

fn run_idle_loop(engine: &mut AsrEngine, commands: Receiver<AsrCommand>) -> Result<()> {
    loop {
        engine.expire_subtitle();
        match commands.recv_timeout(Duration::from_millis(40)) {
            Ok(AsrCommand::Begin { stem }) => {
                engine.begin(stem);
            }
            Ok(AsrCommand::Finish { done }) => {
                engine.finish();
                let _ = done.send(());
            }
            Ok(AsrCommand::UpdateSettings(settings)) => {
                engine.update_settings(&settings);
            }
            Ok(AsrCommand::Shutdown) => break,
            Err(crossbeam_channel::RecvTimeoutError::Disconnected) => break,
            Err(crossbeam_channel::RecvTimeoutError::Timeout) => {
                if engine.active
                    && let Err(err) = engine.step()
                {
                    engine
                        .sink
                        .update(|s| s.error = Some(format!("转写出错：{err:#}")));
                }
            }
        }
    }
    Ok(())
}

struct AsrEngine {
    asr: Option<StreamingAsr>,
    store: TranscriptStore,
    sink: EventSink,
    transcript_stem: Option<PathBuf>,
    active: bool,
    current_line: String,
    ring: AudioRing,
    subtitles: SubtitleQueue,
}

impl AsrEngine {
    fn update_settings(&mut self, settings: &crate::settings::Settings) {
        if let Some(asr) = self.asr.as_mut() {
            asr.update_settings(settings);
        }
    }

    fn begin(&mut self, stem: PathBuf) {
        self.ring.clear();
        self.transcript_stem = Some(stem);
        self.store.clear();
        if let Some(asr) = self.asr.as_mut() {
            asr.reset();
        }
        self.active = true;
        self.current_line.clear();
        self.subtitles.clear();
        self.sink.update(|s| {
            s.subtitle.clear();
            s.segments.clear();
            s.latency_ms = None;
            s.error = None;
        });
    }

    fn step(&mut self) -> Result<()> {
        // Keep at most one hop of backlog so captions never trail live audio.
        self.ring.trim_to(HOP_48K * 2);
        let audio = self.ring.take(HOP_48K);
        if audio.is_empty() {
            return Ok(());
        }
        let now = Instant::now();
        let out = if let Some(asr) = self.asr.as_mut() {
            asr.push(&audio);
            asr.step(false)?
        } else {
            None
        };
        if let Some(out) = out {
            if let Some(segment) = out.committed {
                self.publish(segment, now);
            }
            // Drafts only fill an empty slot; they never displace a finalized
            // subtitle before its minimum display time has elapsed.
            if !out.tentative.is_empty() {
                self.show_draft(out.tentative, now);
            }
            tracing::debug!(latency_ms = out.latency_ms, "asr step");
            if out.latency_ms > 0 {
                self.sink.update(|s| s.latency_ms = Some(out.latency_ms));
            }
        }
        Ok(())
    }

    fn show_draft(&mut self, text: String, now: Instant) {
        if let Some(next) = self.subtitles.set_draft(&text, now) {
            self.sink.update(|s| s.subtitle = next);
        }
    }

    #[cfg(test)]
    fn show_subtitle(&mut self, text: String) {
        if let Some(next) = self.subtitles.push_committed(&text, Instant::now()) {
            self.sink.update(|s| s.subtitle = next);
        }
    }

    fn expire_subtitle(&mut self) {
        if let Some(next) = self.subtitles.tick(Instant::now()) {
            self.sink.update(|s| s.subtitle = next);
        }
    }

    fn finish(&mut self) {
        self.active = false;
        let mut final_segments = Vec::new();
        if let Some(asr) = self.asr.as_mut() {
            // Only flush the remaining tentative hypothesis; re-inferring
            // overlapping buffered audio on stop would duplicate the tail.
            if let Ok(Some(last)) = asr.finish() {
                final_segments.push(last);
            }
        }
        for segment in final_segments {
            self.publish(segment, Instant::now());
        }
        if let Some(stem) = self.transcript_stem.take()
            && self.sink.settings().save_transcript
        {
            match self.store.save(&stem) {
                Ok(files) => {
                    let names: Vec<String> = files
                        .iter()
                        .map(|p| {
                            p.file_name()
                                .unwrap_or_default()
                                .to_string_lossy()
                                .into_owned()
                        })
                        .collect();
                    self.sink.update(|s| s.last_files.extend(names));
                }
                Err(err) => self
                    .sink
                    .update(|s| s.error = Some(format!("保存转写文本失败：{err:#}"))),
            }
        }
        self.current_line.clear();
        // Keep the final subtitle on screen for SUBTITLE_HOLD; the loop's
        // expire_subtitle clears it once the hold elapses.
    }

    fn publish(&mut self, segment: Segment, now: Instant) {
        let text = segment.text.trim().to_string();
        if text.is_empty() || is_suspicious(&text) {
            return;
        }
        let mut segments = self.sink.snapshot().segments;
        let recent: Vec<&str> = segments
            .iter()
            .rev()
            .take(5)
            .map(|s| s.text.as_str())
            .collect();
        // A single sentence can be decoded again at a split boundary or on
        // stop. Reject near-identical repeats before both the overlay and the
        // saved transcript ever see them.
        if recent.iter().any(|prev| is_duplicate_line(prev, &text)) {
            return;
        }
        let gap = segments
            .last()
            .map(|prev| segment.start_sec - prev.end_sec)
            .unwrap_or(0.0);
        if gap > 1.5 || self.current_line.len() > 80 {
            self.current_line.clear();
        }
        let existing: String = recent.iter().rev().copied().collect();
        let text = dedupe_overlap(&existing, &text);
        let text = text.trim().to_string();
        if text.is_empty() || is_suspicious(&text) {
            return;
        }
        // Authoritative subtitle: guaranteed at least 3 s on screen, and
        // displayed together with the previous line in a two-line overlay.
        if let Some(next) = self.subtitles.push_committed(&text, now) {
            self.sink.update(|s| s.subtitle = next);
        }
        self.current_line.push_str(&text);
        // Merge nearby fragments so both the UI and saved txt/srt/vtt contain
        // readable sentences rather than one tiny entry per half-second hop.
        if let Some(last) = segments
            .last_mut()
            .filter(|last| segment.start_sec - last.end_sec < 0.8)
        {
            last.end_sec = segment.end_sec.max(last.end_sec);
            last.text.push_str(&text);
        } else {
            let mut segment = segment;
            segment.text = text;
            segments.push(segment);
        }
        self.store.replace_all(&segments);
        self.sink.update(|s| s.segments = segments);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::Settings;

    /// End-to-end check of the real engine pipeline (AudioRing -> StreamingAsr
    /// -> publish -> txt/srt/vtt) with a Chinese recording.
    #[test]
    fn engine_saves_chinese_transcript() {
        let Ok(dir) = std::env::var("CAPMATE_ASR_EVAL_DIR") else {
            return;
        };
        let wav = std::path::PathBuf::from(dir).join("zh1.wav");
        if !wav.exists() {
            return;
        }
        let out = std::process::Command::new(config::ffmpeg_path())
            .args([
                "-v",
                "error",
                "-i",
                wav.to_str().unwrap(),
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
        assert!(out.status.success());
        let pcm: Vec<f32> = out
            .stdout
            .chunks_exact(4)
            .map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]]))
            .collect();

        let (asr_model, vad) = config::ensure_bundled_models().expect("bundled models");
        let settings = Settings::default();
        let asr = StreamingAsr::load(&asr_model, &vad, &settings).expect("load ASR");
        let sink = EventSink::for_test(settings);
        let ring = AudioRing::default();
        let store = TranscriptStore::default();
        let mut engine = AsrEngine {
            asr: Some(asr),
            store: store.clone(),
            sink: sink.clone(),
            transcript_stem: None,
            active: false,
            current_line: String::new(),
            ring,
            subtitles: SubtitleQueue::default(),
        };
        let stem = std::env::temp_dir().join("capmate-engine-zh-test");
        engine.begin(stem.clone());
        for chunk in pcm.chunks(HOP_48K) {
            engine.ring.push(chunk);
            engine.step().expect("step");
        }
        engine.finish();
        assert!(
            !sink.snapshot().subtitle.is_empty(),
            "subtitle must remain visible after speech ends"
        );
        let txt = std::fs::read_to_string(stem.with_extension("txt")).expect("saved txt");
        assert!(
            txt.contains("今天我们来测试实时字幕效果"),
            "unexpected transcript: {txt}"
        );
        assert!(
            txt.contains("用来检查转写是否准确、完整、流畅"),
            "unexpected transcript: {txt}"
        );
        assert!(stem.with_extension("srt").exists());
        assert!(stem.with_extension("vtt").exists());
    }

    #[test]
    fn subtitle_hold_keeps_text_until_expiry() {
        let sink = EventSink::for_test(Settings::default());
        let mut engine = AsrEngine {
            asr: None,
            store: TranscriptStore::default(),
            sink: sink.clone(),
            transcript_stem: None,
            active: false,
            current_line: String::new(),
            ring: AudioRing::default(),
            subtitles: SubtitleQueue::default(),
        };
        assert!(SUBTITLE_HOLD >= Duration::from_secs(12));
        engine.show_subtitle("保持显示的中文".into());
        engine.expire_subtitle();
        assert_eq!(sink.snapshot().subtitle, "保持显示的中文");
        std::thread::sleep(Duration::from_secs(2));
        engine.expire_subtitle();
        assert_eq!(sink.snapshot().subtitle, "保持显示的中文");
    }

    #[test]
    fn publish_rejects_repeated_sentence() {
        let sink = EventSink::for_test(Settings::default());
        let mut engine = AsrEngine {
            asr: None,
            store: TranscriptStore::default(),
            sink: sink.clone(),
            transcript_stem: None,
            active: false,
            current_line: String::new(),
            ring: AudioRing::default(),
            subtitles: SubtitleQueue::default(),
        };
        let now = Instant::now();
        engine.publish(
            Segment {
                start_sec: 0.0,
                end_sec: 2.0,
                text: "今天测试实时字幕效果".into(),
            },
            now,
        );
        engine.publish(
            Segment {
                start_sec: 2.0,
                end_sec: 4.0,
                text: "今天测试实时字幕效果。".into(),
            },
            now + Duration::from_secs(4),
        );
        assert_eq!(sink.snapshot().segments.len(), 1);
        assert_eq!(sink.snapshot().subtitle, "今天测试实时字幕效果");
    }
}
