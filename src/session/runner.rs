//! Session runner: manages the active recording pipeline and file finalization.

use crate::{
    asr::AsrCommand,
    audio::{AudioChunk, capture as audio_capture, ring::AudioRing},
    capture::{VideoPacket, sources, video},
    config,
    mux::{finalize, video_encoder, wav_writer},
    session::Command,
    settings::Settings,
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
    _video_tx: Option<Sender<VideoPacket>>,
    audio: JoinHandle<Result<()>>,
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
                self.sink.apply_settings(settings);
                let _ = self
                    .asr_tx
                    .send(AsrCommand::UpdateSettings(self.sink.settings()));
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
        let options = sources::list()?;
        self.sink.update(|s| {
            s.sources = options.clone();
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
        let with_video = state.record_video && settings.save_video;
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
        let audio = audio_capture::spawn(
            self.sink.clone(),
            stop.clone(),
            self.ring.clone(),
            if keep_wav { vec![wav_tx] } else { vec![] },
        );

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
            _video_tx: video_tx,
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
        if let Err(err) = active.audio.join().unwrap_or(Ok(())) {
            tracing::warn!(?err, "audio capture ended with error");
        }
        if let Some(video_thread) = active.video.take()
            && let Err(err) = video_thread.join().unwrap_or(Ok(()))
        {
            tracing::warn!(?err, "video capture ended with error");
        }
        let audio_wav = match active.wav.take() {
            Some(handle) => Some(
                handle
                    .join()
                    .unwrap_or_else(|_| Err(anyhow::anyhow!("WAV writer panicked")))?,
            ),
            None => None,
        };
        let video_only = match active.encoder.take() {
            Some(handle) => match handle.join() {
                Ok(Ok((path, _))) => Some(path),
                Ok(Err(err)) => {
                    tracing::warn!(?err, "video encoder ended with error");
                    self.sink.update(|s| {
                        s.error = Some(format!("视频编码失败，已保留音频与转写文本：{err:#}"))
                    });
                    None
                }
                Err(_) => None,
            },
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
