//! GPUI-based user interface: a compact main window, a tabbed settings window,
//! an about window, a top mini window, and an always-on-top subtitle overlay.

pub mod about_window;
pub mod components;
pub mod drag;
pub mod main_window;
pub mod menus;
pub mod mini_window;
pub mod native_close;
pub mod settings_controls;
pub mod settings_tabs;
pub mod settings_window;
pub mod splash_window;
pub mod subtitle_window;
pub mod theme;
pub mod transcript_panel;
pub mod window_manager;

use crate::session::Session;
use gpui_kit::{App, Global, Task};

#[derive(Clone)]
pub struct SessionHandle(pub Session);

impl Global for SessionHandle {}

pub fn open_splash(cx: &mut App) -> Task<()> {
    window_manager::open_splash(cx)
}

pub fn open_windows(cx: &mut App, session: Session) {
    window_manager::open_windows(cx, session);
}
