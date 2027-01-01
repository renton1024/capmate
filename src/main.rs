//! Capmate — local-first screen/audio recorder with real-time ASR subtitles.
// `as_chunks` is newer than our minimum supported Rust version; `chunks_exact`
// is clearer for fixed-size PCM downsampling and frame decoding.
#![allow(clippy::chunks_exact_to_as_chunks)]

mod actions;
mod asr;
mod audio;
mod capture;
mod config;
mod hotkey;
mod mux;
mod session;
mod settings;
mod state;
mod transcript;
mod ui;

use gpui_kit::{Global, application};
use session::Session;
use state::EventSink;

struct HotkeyGuard(#[allow(dead_code)] global_hotkey::GlobalHotKeyManager);
impl Global for HotkeyGuard {}

fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "capmate=info,warn".into()),
        )
        .init();

    application()
        .with_assets(gpui_kit_assets::AllAssets)
        .run(|cx| {
            // Closing or replacing the main window must not terminate the app:
            // the subtitle overlay and mini window remain active.
            cx.set_quit_mode(gpui_kit::QuitMode::Explicit);
            gpui_kit::init(cx);
            gpui_kit::component::theme::Theme::change(
                gpui_kit::component::theme::ThemeMode::Dark,
                None,
                cx,
            );
            let sink = EventSink::new(cx);
            // Show the splash first and wait for the native window to exist
            // before spawning the model-loading ASR thread. Otherwise a warm
            // model cache can finish loading before the splash paints at all.
            let splash_ready = ui::open_splash(cx);
            cx.spawn(async move |app| {
                let _ = splash_ready.await;
                app.update(|cx| {
                    let session = Session::new(sink.clone());
                    actions::register(cx, session.clone());

                    let hotkey_session = session.clone();
                    match hotkey::register(move || hotkey_session.toggle()) {
                        Ok(manager) => cx.set_global(HotkeyGuard(manager)),
                        Err(err) => sink.update(|s| {
                            s.error = Some(format!("全局快捷键注册失败：{err}（仍可点击按钮控制）"))
                        }),
                    }

                    ui::open_windows(cx, session);
                });
            })
            .detach();
        });
}
