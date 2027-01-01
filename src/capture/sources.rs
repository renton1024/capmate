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

/// Trigger the macOS screen-recording permission dialog once, returning whether
/// access is granted. Used only on an explicit user action (opening the picker).
#[cfg(target_os = "macos")]
pub fn request_screen_capture() -> bool {
    unsafe extern "C" {
        fn CGRequestScreenCaptureAccess() -> bool;
    }
    unsafe { CGRequestScreenCaptureAccess() }
}

#[cfg(not(target_os = "macos"))]
pub fn request_screen_capture() -> bool {
    true
}

/// Open the OS privacy pane where screen-recording permission is granted.
pub fn open_privacy_settings() {
    #[cfg(target_os = "macos")]
    let _ = std::process::Command::new("open")
        .arg("x-apple.systempreferences:com.apple.preference.security?Privacy_ScreenCapture")
        .spawn();
    #[cfg(target_os = "windows")]
    let _ = std::process::Command::new("cmd")
        .args(["/C", "start", "ms-settings:privacy-screen"])
        .spawn();
    #[cfg(target_os = "linux")]
    let _ = ();
}

/// Actionable hint shown when ScreenCaptureKit refuses to enumerate.
pub const PERMISSION_HINT: &str = "屏幕录制权限未生效：请在「系统设置 → 隐私与安全性 → 录屏与系统录音」中移除旧的 Capmate 条目并重新开启，然后退出并重新打开 Capmate";

pub fn list() -> Result<Vec<CaptureOption>> {
    let mut options = Vec::new();
    let sources = pinray::enumerate_sources().map_err(|err| {
        let text = err.to_string();
        if text.contains("denied screen recording")
            || text.contains("screen recording permission")
            || text.contains("not authorized")
        {
            anyhow::anyhow!("{PERMISSION_HINT}")
        } else {
            anyhow::Error::from(err)
        }
    })?;
    for source in sources {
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
