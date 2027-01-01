//! Session runner: manages the active recording pipeline and file finalization.

use crate::{
    asr::AsrCommand,
    audio::{AudioChunk, capture as audio_capture, ring::AudioRing},
    capture::{VideoPacket, sources, video},
    config,
    mux::{finalize, video_encoder, wav_writer},
    session::Command,
    settings::{AudioSourceMode, Settings},
    state::{EventSink, Phase},
};
use anyhow::Result;
use crossbeam_channel::{Sender, bounded};
use std::{
    path::PathBuf,
    sync::Arc,
    sync::atomic::{AtomicBool, Ordering},
    thread::JoinHandle,
    time::Duration,
};

pub(super) struct ActiveSession {
    stop: Arc<AtomicBool>,
    audio_stop: Arc<AtomicBool>,
    /// Extra WAV senders kept for audio-source hot-swap; must be dropped before
    /// joining the WAV writer on stop.
    audio_out: Vec<Sender<AudioChunk>>,
    /// Extra video sender kept for the capture thread; must be dropped before
    /// joining the video encoder on stop.
    video_tx: Option<Sender<VideoPacket>>,
    audio: Option<JoinHandle<Result<()>>>,
    wav: Option<JoinHandle<Result<PathBuf>>>,
    video: Option<JoinHandle<Result<()>>>,
    encoder: Option<JoinHandle<Result<video_encoder::EncoderResult>>>,
    stem: PathBuf,
    with_video: bool,
    keep_audio: bool,
}

pub struct Runner {
    pub sink: EventSink,
    pub asr_tx: Sender<AsrCommand>,
    pub ring: AudioRing,
    pub active: Option<ActiveSession>,
    pub shutting_down: bool,
}

impl Runner {
    pub fn handle(&mut self, command: Command) -> Result<()> {
        match command {
            Command::RefreshSources => self.refresh_sources(),
            Command::OpenSourcePicker => self.refresh_sources_with_prompt(),
            Command::Select(option) => {
                self.sink.update(|s| s.selected = option);
                Ok(())
            }
            Command::ToggleVideo => {
                let next = !self.sink.snapshot().record_video;
                self.mutate_settings(|s| s.record_video = next);
                if next {
                    // Enabling video capture is an explicit user action: allow
                    // the OS to ask for screen recording permission once.
                    self.refresh_sources_with_prompt()?;
                }
                Ok(())
            }
            Command::SetSubtitleFont(size) => {
                let size = size.clamp(14.0, 48.0);
                self.mutate_settings(|s| s.subtitle_font_size = size);
                Ok(())
            }
            Command::ToggleSubtitles => {
                let next = !self.sink.snapshot().subtitle_visible;
                self.mutate_settings(|s| s.subtitle_visible = next);
                Ok(())
            }
            Command::ToggleTranscript => {
                let next = !self.sink.snapshot().transcript_collapsed;
                self.mutate_settings(|s| s.transcript_collapsed = next);
                Ok(())
            }
            Command::UpdateSettings(settings) => {
                let previous = self.sink.settings();
                self.sink.apply_settings(settings.clone());
                let _ = self
                    .asr_tx
                    .send(AsrCommand::UpdateSettings(self.sink.settings()));
                if previous.audio_source != settings.audio_source && self.active.is_some() {
                    self.restart_audio(settings.audio_source)?;
                }
                Ok(())
            }
            Command::ShowNotice(notice) => {
                self.sink.update(|s| s.notice = notice);
                Ok(())
            }
            Command::Toggle => {
                if self.active.is_some() {
                    self.stop()
                } else {
                    self.start()
                }
            }
            Command::Shutdown => {
                self.shutting_down = true;
                self.shutdown();
                Ok(())
            }
        }
    }

    fn mutate_settings(&self, f: impl FnOnce(&mut Settings)) {
        let mut settings = self.sink.settings();
        f(&mut settings);
        self.sink.apply_settings(settings);
        let _ = self
            .asr_tx
            .send(AsrCommand::UpdateSettings(self.sink.settings()));
    }

    /// Swap audio inputs while a session is running without restarting WAV
    /// recording or the ASR pipeline. The WAV sender channels stay alive so the
    /// output file and transcript remain continuous.
    fn restart_audio(&mut self, mode: AudioSourceMode) -> Result<()> {
        let sink = self.sink.clone();
        let ring = self.ring.clone();
        let Some(active) = self.active.as_mut() else {
            return Ok(());
        };
        active.audio_stop.store(true, Ordering::Relaxed);
        if let Some(previous) = active.audio.take()
            && let Err(err) = previous.join().unwrap_or(Ok(()))
        {
            tracing::warn!(?err, "previous audio capture ended with error");
        }
        let stop = Arc::new(AtomicBool::new(false));
        active.audio = Some(audio_capture::spawn(
            sink,
            stop.clone(),
            ring,
            active.audio_out.clone(),
            mode,
        ));
        active.audio_stop = stop;
        Ok(())
    }

    pub fn shutdown(&mut self) {
        if self.active.is_some() {
            let _ = self.stop();
        }
        let _ = self.asr_tx.send(AsrCommand::Shutdown);
        self.sink.shutdown();
    }

    fn refresh_sources(&self) -> Result<()> {
        if !sources::screen_capture_authorized() {
            self.sink.update(|s| {
                s.sources.clear();
                s.selected = None;
            });
            return Ok(());
        }
        self.refresh_sources_with_prompt()
    }

    fn refresh_sources_with_prompt(&self) -> Result<()> {
        // macOS: preflight before enumerating. pinray::enumerate_sources()
        // calls CGRequestScreenCaptureAccess() on every invocation, which made
        // the picker re-request permission on each click and surface a raw
        // English "user denied" error. Ask at most once per explicit action.
        if !sources::screen_capture_authorized() {
            let granted = sources::request_screen_capture();
            self.sink.update(|s| {
                s.sources.clear();
                s.selected = None;
                if !granted {
                    s.error = Some(sources::PERMISSION_HINT.into());
                }
            });
            return Ok(());
        }
        let options = sources::list()?;
        self.sink.update(|s| {
            s.sources = options.clone();
            if s.error.as_deref() == Some(sources::PERMISSION_HINT) {
                s.error = None;
            }
            if s.selected.is_none() {
                s.selected = options.first().cloned();
            }
        });
        Ok(())
    }

    fn start(&mut self) -> Result<()> {
        if self.active.is_some() {
            return Ok(());
        }
        config::ensure_bundled_models()?;
        let state = self.sink.snapshot();
        if !state.model_ready {
            anyhow::bail!("本地模型仍在加载，请稍候再开始录制");
        }
        let settings = self.sink.settings();
        let mut with_video = state.record_video && settings.save_video;
        if with_video && !sources::screen_capture_authorized() {
            // Audio capture and ASR must never be blocked by screen-recording
            // permissions: degrade to pure audio with a concise notice.
            with_video = false;
            self.sink
                .update(|s| s.error = Some("屏幕录制权限未生效，已按纯音频模式开始录制".into()));
        }
        let target = if with_video {
            if state.selected.is_none() && state.sources.is_empty() {
                self.refresh_sources_with_prompt()?;
            }
            let state = self.sink.snapshot();
            video::ensure_selected(&state.selected)?;
            state.selected.clone()
        } else {
            None
        };
        let output_dir = config::prepare_output_dir(&settings.output_dir)?;

        self.sink.update(|s| {
            s.phase = Phase::Starting;
            s.error = None;
            s.notice = None;
            s.last_files.clear();
        });

        let stamp = config::session_stem();
        let stem = output_dir.join(if with_video {
            format!("{stamp}-video")
        } else {
            format!("{stamp}-audio")
        });
        // Audio is always needed for ASR; the WAV file is kept, used only as a
        // temporary mux input, or skipped entirely according to settings.
        let keep_audio = settings.save_audio;
        let audio_wav = if keep_audio {
            stem.with_extension("wav")
        } else {
            stem.with_extension("capmate-tmp.wav")
        };
        self.ring.clear();
        self.asr_tx.send(AsrCommand::Begin { stem: stem.clone() })?;

        let (wav_tx, wav_rx) = bounded::<AudioChunk>(256);
        let stop = Arc::new(AtomicBool::new(false));
        let keep_wav = keep_audio || with_video;
        let wav = if keep_wav {
            Some(wav_writer::spawn(audio_wav.clone(), wav_rx))
        } else {
            None
        };
        let audio_stop = Arc::new(AtomicBool::new(false));
        let audio_out = if keep_wav { vec![wav_tx] } else { vec![] };
        let audio = Some(audio_capture::spawn(
            self.sink.clone(),
            audio_stop.clone(),
            self.ring.clone(),
            audio_out.clone(),
            settings.audio_source,
        ));

        let (video_thread, encoder, video_tx) = if with_video {
            let (video_tx, video_rx) = bounded::<VideoPacket>(16);
            let encoding = video_encoder::VideoEncoding {
                fps: settings.video_fps,
                crf: settings.video_crf,
                preset: settings.video_preset.clone(),
            };
            let encoder =
                video_encoder::spawn(stem.with_extension("video-only.mp4"), video_rx, encoding);
            let video_thread = video::spawn(
                target.expect("checked above"),
                self.sink.clone(),
                stop.clone(),
                video_tx.clone(),
                settings.video_fps,
            );
            (Some(video_thread), Some(encoder), Some(video_tx))
        } else {
            (None, None, None)
        };

        self.active = Some(ActiveSession {
            stop,
            audio_stop,
            audio_out,
            video_tx,
            audio,
            wav,
            video: video_thread,
            encoder,
            stem,
            with_video,
            keep_audio,
        });
        self.sink.update(|s| s.phase = Phase::Recording);
        Ok(())
    }

    fn stop(&mut self) -> Result<()> {
        let Some(mut active) = self.active.take() else {
            return Ok(());
        };
        self.sink.update(|s| {
            s.phase = Phase::Stopping;
            s.status = "正在保存录音与转写…".into();
        });
        active.stop.store(true, Ordering::Relaxed);
        active.audio_stop.store(true, Ordering::Relaxed);
        if let Some(audio) = active.audio.take()
            && let Err(err) = audio.join().unwrap_or(Ok(()))
        {
            tracing::warn!(?err, "audio capture ended with error");
            self.sink.update(|s| {
                s.error = Some(format!("音频采集失败：{err:#}"));
            });
        }
        // The session keeps a clone of the WAV senders so audio input can be
        // hot-swapped; release them now so the WAV writer sees EOF and exits.
        active.audio_out.clear();
        if let Some(video_thread) = active.video.take()
            && let Err(err) = video_thread.join().unwrap_or(Ok(()))
        {
            tracing::warn!(?err, "video capture ended with error");
        }
        // Drop the session-owned video sender before joining the encoder:
        // video_encoder waits for the frame channel to close before closing
        // FFmpeg's stdin. Holding this clone forever hangs "Saving" indefinitely.
        drop(active.video_tx.take());
        let audio_wav = match active.wav.take() {
            Some(handle) => Some(
                handle
                    .join()
                    .unwrap_or_else(|_| Err(anyhow::anyhow!("WAV writer panicked")))?,
            ),
            None => None,
        };
        let video_only = match active.encoder.take() {
            Some(handle) => {
                // Never let a stalled FFmpeg leave the UI stuck in "Saving"
                // forever: audio and transcript must still be finalized.
                let (done_tx, done_rx) = bounded::<Result<video_encoder::EncoderResult>>(1);
                let _ = std::thread::Builder::new()
                    .name("capmate-encoder-wait".into())
                    .spawn(move || {
                        let _ = done_tx.send(handle.join().unwrap_or_else(|_| {
                            Err(anyhow::anyhow!("video encoder thread panicked"))
                        }));
                    });
                match done_rx.recv_timeout(Duration::from_secs(20)) {
                    Ok(Ok((path, _))) => Some(path),
                    Ok(Err(err)) => {
                        tracing::warn!(?err, "video encoder ended with error");
                        self.sink.update(|s| {
                            s.error = Some(format!("视频编码失败，已保留音频与转写文本：{err:#}"))
                        });
                        None
                    }
                    Err(_) => {
                        tracing::error!("video encoder timed out while saving");
                        self.sink.update(|s| {
                            s.error = Some("视频编码超时，已保留音频与转写文本".into())
                        });
                        None
                    }
                }
            }
            None => None,
        };

        // ASR commands are FIFO: Finish runs after Begin and before Shutdown.
        let (done_tx, done_rx) = bounded::<()>(1);
        let _ = self.asr_tx.send(AsrCommand::Finish { done: done_tx });
        if done_rx.recv_timeout(Duration::from_secs(8)).is_err() {
            self.sink.update(|s| s.error = Some("转写保存超时".into()));
        }

        let mut files = Vec::new();
        if active.with_video {
            let mp4 = active.stem.with_extension("mp4");
            match (video_only, audio_wav.as_deref()) {
                (Some(video_path), Some(wav_path)) => {
                    match finalize::mux(&video_path, wav_path, &mp4) {
                        Ok(_) => {
                            files.push(mp4);
                            let _ = std::fs::remove_file(&video_path);
                        }
                        Err(err) => {
                            tracing::error!(?err, "video mux failed");
                            self.sink.update(|s| {
                                s.error = Some(format!("音视频封装失败，已保留独立文件：{err:#}"))
                            });
                            files.push(video_path);
                            if active.keep_audio
                                && let Some(wav) = audio_wav.clone()
                            {
                                files.push(wav);
                            }
                        }
                    }
                }
                (Some(video_path), None) => {
                    files.push(video_path);
                    self.sink
                        .update(|s| s.error = Some("缺少音频轨道，已仅保存视频".into()));
                }
                _ => {
                    self.sink
                        .update(|s| s.error = Some("未采集到视频帧，已保留音频与转写文本".into()));
                }
            }
        } else if active.keep_audio
            && let Some(wav) = audio_wav.clone()
        {
            files.push(wav);
        }
        // Remove the temporary WAV created solely to supply audio to the MP4.
        if !active.keep_audio
            && let Some(wav) = audio_wav
        {
            let _ = std::fs::remove_file(wav);
        }

        let names: Vec<String> = files
            .iter()
            .map(|p| {
                p.file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .into_owned()
            })
            .collect();
        let text_files = self.sink.snapshot().last_files;
        let saved = [names.clone(), text_files.clone()].concat();
        self.sink.update(|s| {
            s.phase = Phase::Idle;
            s.status = if saved.is_empty() {
                "录制完成（未勾选保存文件）".into()
            } else {
                format!("已保存 {}", saved.join("、"))
            };
            s.last_files = saved;
        });
        Ok(())
    }
}
