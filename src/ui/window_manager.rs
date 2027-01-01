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
    AnyWindowHandle, App, AppContext, Bounds, Entity, Global, Pixels, Task, TitlebarOptions,
    WindowBounds, WindowOptions, point, px, size,
};
use std::time::{Duration, Instant};

pub const MAIN_WIDTH: f32 = 420.;
/// Keep the splash visible long enough to be perceived even on a warm cache.
const MIN_SPLASH_VISIBLE: Duration = Duration::from_millis(900);

/// Handles of the switchable windows. The subtitle overlay always stays open.
#[derive(Default)]
pub struct WindowHandles {
    pub main: Option<AnyWindowHandle>,
    pub mini: Option<AnyWindowHandle>,
    pub generation: u64,
    pub main_opened: bool,
    pub splash_opened_at: Option<Instant>,
    pub finish_pending: bool,
}

impl Global for WindowHandles {}

pub fn open_splash(cx: &mut App) -> Task<()> {
    cx.set_global(WindowHandles::default());
    cx.global_mut::<WindowHandles>().splash_opened_at = Some(Instant::now());
    splash_window::open(cx)
}

pub fn open_windows(cx: &mut App, session: Session) {
    cx.set_global(menus::MenuHandles::default());
    cx.set_global(SessionHandle(session.clone()));
    cx.global_mut::<WindowHandles>()
        .splash_opened_at
        .get_or_insert_with(Instant::now);

    let state = cx.global::<GlobalUiState>().0.clone();
    let s = session.clone();
    cx.observe(&state, move |entity: Entity<UiState>, cx: &mut App| {
        if !entity.read(cx).loading {
            finish_startup(cx, s.clone());
        }
    })
    .detach();

    finish_startup(cx, session.clone());
    subtitle_window::open(cx, SessionHandle(session));
}

/// Dismiss the splash and open the main window once the model is ready and the
/// splash has been on screen for at least `MIN_SPLASH_VISIBLE`.
fn finish_startup(cx: &mut App, session: Session) {
    let (main_opened, finish_pending, elapsed) = {
        let handles = cx.global::<WindowHandles>();
        (
            handles.main_opened,
            handles.finish_pending,
            handles
                .splash_opened_at
                .map(|started| started.elapsed())
                .unwrap_or(MIN_SPLASH_VISIBLE),
        )
    };
    if main_opened || finish_pending {
        return;
    }
    if elapsed >= MIN_SPLASH_VISIBLE {
        splash_window::close(cx);
        menus::close_all(cx);
        open_main(cx, session);
        return;
    }

    cx.global_mut::<WindowHandles>().finish_pending = true;
    let (tx, rx) = async_channel::bounded::<()>(1);
    std::thread::Builder::new()
        .name("capmate-splash-hold".into())
        .spawn(move || {
            std::thread::sleep(MIN_SPLASH_VISIBLE.saturating_sub(elapsed));
            let _ = tx.try_send(());
        })
        .expect("spawn splash hold");
    cx.spawn(async move |app| {
        let _ = rx.recv().await;
        app.update(|cx| {
            cx.global_mut::<WindowHandles>().finish_pending = false;
            finish_startup(cx, session);
        });
    })
    .detach();
}

/// Restore (or open) the full main window and dismiss the mini window.
pub fn open_main(cx: &mut App, session: Session) {
    close_mini(cx);
    close_main(cx);
    menus::close_all(cx);
    cx.global_mut::<WindowHandles>().main_opened = true;

    let s = session.settings();
    let height = main_window::content_height(!s.transcript_collapsed, 0.0);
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
