//! Shared UI state and thread-safe bridge into GPUI's main thread.

use crate::settings::Settings;
use gpui_kit::{App, AppContext, Entity, Global};
use parking_lot::Mutex;
use std::sync::Arc;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Phase {
    #[default]
    Idle,
    Starting,
    Recording,
    Stopping,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CaptureKind {
    Display,
    Window,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CaptureOption {
    pub id: String,
    pub label: String,
    pub kind: CaptureKind,
}

#[derive(Clone, Debug)]
pub struct Segment {
    pub start_sec: f64,
    pub end_sec: f64,
    pub text: String,
}

#[derive(Clone, Debug, Default)]
pub struct UiState {
    pub phase: Phase,
    pub status: String,
    pub error: Option<String>,
    pub notice: Option<String>,
    pub model_ready: bool,
    pub model_error: Option<String>,
    pub loading: bool,
    pub loading_progress: f32,
    pub loading_status: String,
    pub latency_ms: Option<u64>,
    pub audio_level: f32,
    pub sources: Vec<CaptureOption>,
    pub selected: Option<CaptureOption>,
    pub record_video: bool,
    pub subtitle: String,
    pub subtitle_visible: bool,
    pub subtitle_font_size: f32,
    pub transcript_collapsed: bool,
    pub segments: Vec<Segment>,
    pub last_files: Vec<String>,
    pub settings: Settings,
}

/// GPUI owns the canonical UI state as an Entity so worker-thread updates go
/// through `AsyncApp::update_entity`, which flushes effects and repaints views.
#[derive(Clone)]
pub struct GlobalUiState(pub Entity<UiState>);
impl Global for GlobalUiState {}

/// Send + Sync handle usable from any worker thread.
#[derive(Clone)]
pub struct EventSink {
    tx: async_channel::Sender<UiState>,
    state: Arc<Mutex<UiState>>,
    settings: Arc<Mutex<Settings>>,
    shutting_down: Arc<Mutex<bool>>,
}

impl EventSink {
    pub fn new(cx: &mut App) -> Self {
        let settings = Settings::load();
        let state = UiState {
            status: "正在初始化本地模型…".into(),
            loading: true,
            loading_progress: 0.04,
            loading_status: "正在启动 Capmate…".into(),
            record_video: settings.record_video,
            subtitle_visible: settings.subtitle_visible,
            subtitle_font_size: settings.subtitle_font_size,
            transcript_collapsed: settings.transcript_collapsed,
            settings: settings.clone(),
            ..Default::default()
        };
        let entity = cx.new(|_| state.clone());
        cx.set_global(GlobalUiState(entity.clone()));
        let (tx, rx) = async_channel::unbounded::<UiState>();
        cx.spawn(async move |app| {
            while let Ok(mut snapshot) = rx.recv().await {
                // Coalesce bursts (audio level + ASR hops) into the freshest
                // snapshot so the overlay never renders stale intermediate text.
                while let Ok(next) = rx.try_recv() {
                    snapshot = next;
                }
                app.update(|app| {
                    app.update_entity(&entity, |state, cx| {
                        *state = snapshot;
                        cx.notify();
                    });
                    // Refresh after the entity update: GPUI must see the dirty
                    // views before scheduling a frame, otherwise the always-on-top
                    // transparent subtitle window can keep displaying an old frame.
                    app.refresh_windows();
                });
            }
        })
        .detach();
        Self {
            tx,
            state: Arc::new(Mutex::new(state)),
            settings: Arc::new(Mutex::new(settings)),
            shutting_down: Arc::new(Mutex::new(false)),
        }
    }

    pub fn snapshot(&self) -> UiState {
        self.state.lock().clone()
    }

    pub fn settings(&self) -> Settings {
        self.settings.lock().clone()
    }

    /// Apply a settings change from the coordinator thread: persist to disk and
    /// mirror the runtime fields into the UI state in a single snapshot.
    pub fn apply_settings(&self, mut settings: Settings) {
        settings.clamp();
        if let Err(err) = settings.save() {
            tracing::warn!(?err, "failed to save settings");
        }
        *self.settings.lock() = settings.clone();
        self.update(|s| {
            s.settings = settings.clone();
            s.record_video = settings.record_video;
            s.subtitle_visible = settings.subtitle_visible;
            s.subtitle_font_size = settings.subtitle_font_size;
            s.transcript_collapsed = settings.transcript_collapsed;
        });
    }

    /// Mutate the shared state from any worker thread, then wake the GPUI main
    /// thread to repaint all observing views.
    pub fn update(&self, f: impl FnOnce(&mut UiState)) {
        if *self.shutting_down.lock() {
            return;
        }
        let snapshot = {
            let mut guard = self.state.lock();
            f(&mut guard);
            guard.clone()
        };
        let _ = self.tx.try_send(snapshot);
    }

    pub fn shutdown(&self) {
        *self.shutting_down.lock() = true;
    }

    #[cfg(test)]
    pub fn for_test(settings: Settings) -> Self {
        let state = UiState {
            settings: settings.clone(),
            ..Default::default()
        };
        let (tx, _rx) = async_channel::unbounded::<UiState>();
        Self {
            tx,
            state: Arc::new(Mutex::new(state)),
            settings: Arc::new(Mutex::new(settings)),
            shutting_down: Arc::new(Mutex::new(false)),
        }
    }
}
