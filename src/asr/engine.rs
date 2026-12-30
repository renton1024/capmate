//! Dedicated ASR thread: loads the bundled Whisper model once, then consumes
//! 0.5-second audio hops from `AudioRing` and publishes live subtitles.

use crate::{
    asr::{AsrCommand, align::dedupe_overlap, stream::StreamingAsr},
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
const SUBTITLE_HOLD: Duration = Duration::from_secs(6);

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
    sink.update(|s| s.status = "正在加载本地 Whisper-large-v3-turbo…".into());
    let (whisper_path, vad_path) = config::ensure_bundled_models()?;
    let initial_settings = sink.settings();
    let asr = match StreamingAsr::load(&whisper_path, &vad_path, &initial_settings) {
        Ok(asr) => {
            sink.update(|s| {
                s.model_ready = true;
                s.status = "本地模型已就绪 · 待命".into();
            });
            Some(asr)
        }
        Err(err) => {
            tracing::error!(?err, "failed to load Whisper model");
            sink.update(|s| {
                s.model_error = Some(format!("{err:#}"));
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
        subtitle_hold_until: None,
    };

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
    subtitle_hold_until: Option<Instant>,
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
        self.subtitle_hold_until = None;
        self.sink.update(|s| {
            s.subtitle.clear();
            s.segments.clear();
            s.latency_ms = None;
            s.error = None;
        });
    }

    fn step(&mut self) -> Result<()> {
        // Never let the ASR queue lag more than four hops behind live audio.
        self.ring.trim_to(HOP_48K * 4);
        let audio = self.ring.take(HOP_48K);
        if audio.is_empty() {
            return Ok(());
        }
        let out = if let Some(asr) = self.asr.as_mut() {
            asr.push(&audio);
            asr.step(false)?
        } else {
            None
        };
        if let Some(out) = out {
            if let Some(segment) = out.committed {
                self.publish(segment);
            }
            // An empty tentative (silence or just-committed utterance) must
            // not erase the visible subtitle; only the hold timer does that.
            if !out.tentative.is_empty() {
                self.show_subtitle(out.tentative);
            }
            tracing::debug!(latency_ms = out.latency_ms, "asr step");
            if out.latency_ms > 0 {
                self.sink.update(|s| s.latency_ms = Some(out.latency_ms));
            }
        }
        Ok(())
    }

    fn show_subtitle(&mut self, text: String) {
        let text = text.trim().to_string();
        if text.is_empty() {
            return;
        }
        self.subtitle_hold_until = Some(Instant::now() + SUBTITLE_HOLD);
        self.sink.update(|s| s.subtitle = text);
    }

    fn expire_subtitle(&mut self) {
        if self
            .subtitle_hold_until
            .is_some_and(|until| Instant::now() >= until)
        {
            self.subtitle_hold_until = None;
            self.sink.update(|s| s.subtitle.clear());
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
            self.publish(segment);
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

    fn publish(&mut self, segment: Segment) {
        let text = segment.text.trim().to_string();
        if text.is_empty() {
            return;
        }
        self.show_subtitle(text.clone());
        let mut segments = self.sink.snapshot().segments;
        if segments.last().is_some_and(|prev| prev.text == text) {
            return;
        }
        let gap = segments
            .last()
            .map(|prev| segment.start_sec - prev.end_sec)
            .unwrap_or(0.0);
        if gap > 1.5 || self.current_line.len() > 80 {
            self.current_line.clear();
        }
        let existing: String = segments.iter().map(|s| s.text.as_str()).collect();
        let text = dedupe_overlap(&existing, &text);
        if text.trim().is_empty() {
            return;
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

        let (whisper, vad) = config::ensure_bundled_models().expect("bundled models");
        let settings = Settings::default();
        let asr = StreamingAsr::load(&whisper, &vad, &settings).expect("load ASR");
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
            subtitle_hold_until: None,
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
            subtitle_hold_until: None,
        };
        engine.show_subtitle("保持显示的中文".into());
        engine.expire_subtitle();
        assert_eq!(sink.snapshot().subtitle, "保持显示的中文");
        std::thread::sleep(SUBTITLE_HOLD + Duration::from_millis(150));
        engine.expire_subtitle();
        assert!(sink.snapshot().subtitle.is_empty());
    }
}
