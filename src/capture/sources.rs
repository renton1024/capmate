//! Enumerate capturable displays and windows.

use crate::state::{CaptureKind, CaptureOption};
use anyhow::Result;
use pinray::CaptureSource;

/// Preflight screen-capture authorization without showing the macOS TCC
/// prompt. Startup and passive refreshes use this so a user who only wants
/// audio transcription is never asked for screen recording permission.
#[cfg(target_os = "macos")]
pub fn screen_capture_authorized() -> bool {
    unsafe extern "C" {
        fn CGPreflightScreenCaptureAccess() -> bool;
    }
    unsafe { CGPreflightScreenCaptureAccess() }
}

#[cfg(not(target_os = "macos"))]
pub fn screen_capture_authorized() -> bool {
    true
}

pub fn list() -> Result<Vec<CaptureOption>> {
    let mut options = Vec::new();
    for source in pinray::enumerate_sources()? {
        match source {
            CaptureSource::Display(d) => {
                let label = if d.is_primary {
                    format!("屏幕 · {}（主屏 {}×{}）", d.name, d.width, d.height)
                } else {
                    format!("屏幕 · {}（{}×{}）", d.name, d.width, d.height)
                };
                options.push(CaptureOption {
                    id: d.id.0,
                    label,
                    kind: CaptureKind::Display,
                });
            }
            CaptureSource::Window(w) => {
                let app = w.app_name.unwrap_or_default();
                let title = if w.title.is_empty() {
                    "(无标题)".to_string()
                } else {
                    w.title
                };
                let label = if app.is_empty() {
                    format!("窗口 · {title}")
                } else {
                    format!("窗口 · {app} — {title}")
                };
                options.push(CaptureOption {
                    id: w.id.0,
                    label,
                    kind: CaptureKind::Window,
                });
            }
            _ => {}
        }
    }
    Ok(options)
}
