//! Session coordinator: owns worker threads and connects audio, video, ASR,
//! subtitles, and output files. No heavy work ever runs on the GPUI main thread.

mod runner;

use crate::{
    settings::Settings,
    state::{CaptureOption, EventSink, Phase},
};
use anyhow::Result;
use crossbeam_channel::{Sender, bounded};
use std::time::{Duration, Instant};

pub enum Command {
    RefreshSources,
    /// Explicit user action: enumerate screens/windows, allowing the OS to
    /// prompt for screen-recording permission once.
    OpenSourcePicker,
    Select(Option<CaptureOption>),
    ToggleVideo,
    SetSubtitleFont(f32),
    ToggleSubtitles,
    ToggleTranscript,
    UpdateSettings(Settings),
    ShowNotice(Option<String>),
    Toggle,
    Shutdown,
}

#[derive(Clone)]
pub struct Session {
    cmd: Sender<Command>,
    sink: EventSink,
}

impl Session {
    pub fn new(sink: EventSink) -> Self {
        let (cmd, rx) = bounded::<Command>(32);
        let (asr_tx, asr_rx) = bounded::<crate::asr::AsrCommand>(16);
        let ring = crate::audio::ring::AudioRing::default();
        let store = crate::transcript::TranscriptStore::default();
        crate::asr::engine::spawn(sink.clone(), asr_rx, store, ring.clone());

        let coordinator_sink = sink.clone();
        std::thread::Builder::new()
            .name("capmate-session".into())
            .spawn(move || {
                let mut runner = runner::Runner {
                    sink: coordinator_sink,
                    asr_tx,
                    ring,
                    active: None,
                    shutting_down: false,
                };
                while let Ok(command) = rx.recv() {
                    if runner.shutting_down && !matches!(command, Command::Shutdown) {
                        continue;
                    }
                    if let Err(err) = runner.handle(command) {
                        runner.sink.update(|s| s.error = Some(format!("{err:#}")));
                        tracing::error!(?err, "session error");
                    }
                }
                runner.shutdown();
            })
            .expect("spawn session coordinator");

        // Do not enumerate displays/windows at startup: on macOS that calls
        // CGRequestScreenCaptureAccess and shows a TCC prompt on every launch
        // even when the user only wants audio + live subtitles.
        Self {
            cmd,
            sink: sink.clone(),
        }
    }

    pub fn snapshot(&self) -> crate::state::UiState {
        self.sink.snapshot()
    }

    pub fn settings(&self) -> Settings {
        self.sink.settings()
    }

    pub fn send(&self, command: Command) {
        let _ = self.cmd.try_send(command);
    }

    pub fn refresh_sources(&self) {
        self.send(Command::RefreshSources);
    }

    pub fn toggle(&self) {
        self.send(Command::Toggle);
    }

    /// Trigger a graceful shutdown and return once the active session is idle.
    pub fn shutdown_gracefully(&self) {
        self.send(Command::Shutdown);
    }

    pub fn wait_for_idle(&self, timeout: Duration) -> Result<()> {
        let start = Instant::now();
        while start.elapsed() < timeout {
            if self.sink.snapshot().phase == Phase::Idle {
                return Ok(());
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        anyhow::bail!("等待录制保存超时")
    }

    /// Fast, non-blocking cleanup used inside GPUI's 200 ms quit hook.
    pub fn shutdown_now(&self) {
        self.send(Command::Shutdown);
        self.sink.shutdown();
    }
}
