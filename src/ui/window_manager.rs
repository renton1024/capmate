//! Window lifecycle: splash, main window, taskbar minimization, top mini window,
//! and small popup menus.

use crate::{
    session::Session,
    state::{GlobalUiState, UiState},
    ui::{
        SessionHandle, main_window, menus, mini_window, native_close, splash_window,
        subtitle_window,
    },
};
use gpui_kit::{
    AnyWindowHandle, App, AppContext, Bounds, Entity, Global, Pixels, TitlebarOptions,
    WindowBounds, WindowOptions, point, px, size,
};

pub const MAIN_WIDTH: f32 = 420.;

/// Handles of the switchable windows. The subtitle overlay always stays open.
#[derive(Default)]
pub struct WindowHandles {
    pub main: Option<AnyWindowHandle>,
    pub mini: Option<AnyWindowHandle>,
    pub generation: u64,
    pub main_opened: bool,
}

impl Global for WindowHandles {}

pub fn open_splash(cx: &mut App) {
    splash_window::open(cx);
}

pub fn open_windows(cx: &mut App, session: Session) {
    cx.set_global(WindowHandles::default());
    cx.set_global(menus::MenuHandles::default());
    cx.set_global(SessionHandle(session.clone()));

    let state = cx.global::<GlobalUiState>().0.clone();
    let s = session.clone();
    cx.observe(&state, move |entity: Entity<UiState>, cx: &mut App| {
        if !entity.read(cx).loading && !cx.global::<WindowHandles>().main_opened {
            splash_window::close(cx);
            menus::close_all(cx);
            open_main(cx, s.clone());
        }
    })
    .detach();

    // Already ready (e.g. cached fast load): open immediately.
    if !state.read(cx).loading {
        splash_window::close(cx);
        open_main(cx, session.clone());
    }
    subtitle_window::open(cx, SessionHandle(session));
}

/// Restore (or open) the full main window and dismiss the mini window.
pub fn open_main(cx: &mut App, session: Session) {
    close_mini(cx);
    close_main(cx);
    menus::close_all(cx);
    cx.global_mut::<WindowHandles>().main_opened = true;

    let s = session.settings();
    let height = main_window::content_height(!s.transcript_collapsed, false);
    let bounds = centered_bounds(cx, MAIN_WIDTH, height, false);
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        titlebar: Some(TitlebarOptions {
            title: Some("Capmate".into()),
            ..Default::default()
        }),
        ..Default::default()
    };
    let handle = SessionHandle(session);
    let generation = cx.global::<WindowHandles>().generation;
    let task = gpui_kit::open_window(options, cx, move |_, cx| {
        cx.new(|cx| main_window::MainWindow::new(handle.clone(), cx))
    });
    cx.spawn(async move |app| {
        if let Ok((window, _)) = task.await {
            app.update(|cx| {
                let slots = cx.global_mut::<WindowHandles>();
                if slots.generation == generation {
                    slots.main = Some(window);
                }
            });
        }
    })
    .detach();
}

/// Minimize the main window into the OS taskbar / Dock.
pub fn minimize_to_taskbar(cx: &mut App) {
    close_mini(cx);
    menus::close_all(cx);
    let main = cx.global::<WindowHandles>().main;
    if let Some(handle) = main {
        let _ = handle.update(cx, |_, window, _| window.minimize_window());
    }
}

/// Replace the main window with a small always-on-top bar at the top of screen.
pub fn open_mini(cx: &mut App, session: Session) {
    close_main(cx);
    close_mini(cx);
    menus::close_all(cx);
    mini_window::open(cx, session);
}

fn close_main(cx: &mut App) {
    let handle = cx.global_mut::<WindowHandles>().take_main();
    drop_window(cx, handle, "Capmate");
}

fn close_mini(cx: &mut App) {
    let handle = cx.global_mut::<WindowHandles>().take_mini();
    drop_window(cx, handle, "Capmate Mini");
}

fn drop_window(cx: &mut App, handle: Option<AnyWindowHandle>, title: &str) {
    if handle.is_some() {
        native_close::close_window_by_title(title);
    }
    if let Some(handle) = handle {
        let _ = handle.update(cx, |_, window, _| window.remove_window());
    }
}

pub fn centered_bounds(cx: &App, width: f32, height: f32, top: bool) -> Bounds<Pixels> {
    let w = px(width);
    let h = px(height);
    if let Some(display) = cx.primary_display() {
        let d = display.visible_bounds();
        let x = d.origin.x + (d.size.width - w) / 2.0;
        let y = if top {
            d.origin.y + px(8.)
        } else {
            d.origin.y + (d.size.height - h) / 2.0
        };
        Bounds {
            origin: point(x, y),
            size: size(w, h),
        }
    } else {
        Bounds {
            origin: point(px(120.), px(100.)),
            size: size(w, h),
        }
    }
}

impl WindowHandles {
    fn take_main(&mut self) -> Option<AnyWindowHandle> {
        self.generation += 1;
        self.main.take()
    }

    fn take_mini(&mut self) -> Option<AnyWindowHandle> {
        self.generation += 1;
        self.mini.take()
    }

    pub fn set_mini(&mut self, handle: AnyWindowHandle) {
        self.mini = Some(handle);
    }
}
