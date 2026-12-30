//! Global hotkey (Ctrl+Shift+R / Cmd+Shift+R) to start or stop a session.

use anyhow::Result;
use global_hotkey::{
    GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState,
    hotkey::{Code, HotKey, Modifiers},
};

pub const TOGGLE_HINT: &str = "⌘⇧R / Ctrl+⇧R";

/// Keep the manager alive for the lifetime of the app.
pub fn register(on_toggle: impl Fn() + Send + 'static) -> Result<GlobalHotKeyManager> {
    let manager = GlobalHotKeyManager::new()?;
    // Platform-appropriate primary modifier: Cmd on macOS, Ctrl elsewhere.
    #[cfg(target_os = "macos")]
    let toggle = HotKey::new(Some(Modifiers::SHIFT | Modifiers::META), Code::KeyR);
    #[cfg(not(target_os = "macos"))]
    let toggle = HotKey::new(Some(Modifiers::SHIFT | Modifiers::CONTROL), Code::KeyR);

    manager.register(toggle)?;
    let id = toggle.id();
    std::thread::Builder::new()
        .name("capmate-hotkey".into())
        .spawn(move || {
            let rx = GlobalHotKeyEvent::receiver();
            while let Ok(event) = rx.recv() {
                if event.id == id && event.state == HotKeyState::Pressed {
                    on_toggle();
                }
            }
        })?;
    Ok(manager)
}
