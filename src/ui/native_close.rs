//! Close a native OS window by its title.
//!
//! GPUI 0.3's `Window::remove_window()` only marks its internal window state as
//! removed and does not close the underlying NSWindow / HWND / X11 window. When
//! switching between the main window and the top mini window, we therefore ask
//! the OS to close the native window first, which also fires GPUI's close
//! callback and cleans up its internal state.

pub fn close_window_by_title(title: &str) {
    #[cfg(target_os = "macos")]
    macos::close(title);
    #[cfg(target_os = "windows")]
    windows::close(title);
    #[cfg(target_os = "linux")]
    linux::close(title);
    #[cfg(not(any(target_os = "macos", target_os = "windows", target_os = "linux")))]
    let _ = title;
}

/// Remove the native window shadow (and its faint rounded outline) from the
/// untitled transparent subtitle overlay so only the painted text remains.
pub fn disable_shadow_for_untitled() {
    #[cfg(target_os = "macos")]
    macos::disable_shadow_for_untitled();
}

#[cfg(target_os = "macos")]
mod macos {
    use objc2::{class, msg_send, runtime::AnyObject};

    pub fn close(title: &str) {
        for_each_window(Some(title), |win| unsafe {
            let _: () = msg_send![win, close];
        });
    }

    pub fn disable_shadow_for_untitled() {
        for_each_window(Some(""), |win| unsafe {
            let _: () = msg_send![win, setHasShadow: false];
        });
    }

    fn for_each_window(match_title: Option<&str>, f: impl Fn(*mut AnyObject)) {
        unsafe {
            let app: *mut AnyObject = msg_send![class!(NSApplication), sharedApplication];
            if app.is_null() {
                return;
            }
            let windows: *mut AnyObject = msg_send![app, windows];
            if windows.is_null() {
                return;
            }
            let count: usize = msg_send![windows, count];
            for i in 0..count {
                let win: *mut AnyObject = msg_send![windows, objectAtIndex: i];
                let ns_title: *mut AnyObject = msg_send![win, title];
                let found = if ns_title.is_null() {
                    std::borrow::Cow::Borrowed("")
                } else {
                    let cstr: *const std::ffi::c_char = msg_send![ns_title, UTF8String];
                    if cstr.is_null() {
                        std::borrow::Cow::Borrowed("")
                    } else {
                        std::ffi::CStr::from_ptr(cstr).to_string_lossy()
                    }
                };
                if match_title.is_none_or(|wanted| found == wanted) {
                    f(win);
                }
            }
        }
    }
}

#[cfg(target_os = "windows")]
mod windows {
    use windows_sys::{
        Win32::{
            Foundation::{HWND, LPARAM},
            UI::WindowsAndMessaging::{EnumWindows, GetWindowTextW, PostMessageW, WM_CLOSE},
        },
        core::BOOL,
    };

    pub fn close(title: &str) {
        let target: Vec<u16> = title.encode_utf16().chain(std::iter::once(0)).collect();
        unsafe extern "system" fn callback(hwnd: HWND, lparam: LPARAM) -> BOOL {
            if lparam == 0 {
                return 1;
            }
            let target = unsafe { &*(lparam as *const Vec<u16>) };
            let mut buf = [0u16; 256];
            let len = unsafe { GetWindowTextW(hwnd, buf.as_mut_ptr(), buf.len() as i32) } as usize;
            if len > 0 && buf[..len] == target[..target.len() - 1] {
                unsafe {
                    PostMessageW(hwnd, WM_CLOSE, 0, 0);
                }
            }
            1
        }
        unsafe {
            EnumWindows(Some(callback), &target as *const Vec<u16> as isize);
        }
    }
}

#[cfg(target_os = "linux")]
mod linux {
    use x11rb::{
        connection::Connection,
        protocol::xproto::{ClientMessageData, ClientMessageEvent, ConnectionExt as _, EventMask},
    };

    pub fn close(title: &str) {
        let Ok((conn, _)) = x11rb::connect(None) else {
            return;
        };
        let Some(screen) = conn.setup().roots.first() else {
            return;
        };
        let atom = |name: &[u8]| -> Option<u32> {
            let cookie = conn.intern_atom(false, name).ok()?;
            cookie.reply().ok().map(|r| r.atom)
        };
        let Some(name_atom) = atom(b"_NET_WM_NAME") else {
            return;
        };
        let Some(utf8_atom) = atom(b"UTF8_STRING") else {
            return;
        };
        let Some(delete_atom) = atom(b"WM_DELETE_WINDOW") else {
            return;
        };
        let Ok(cookie) = conn.query_tree(screen.root) else {
            return;
        };
        let Ok(tree) = cookie.reply() else {
            return;
        };
        for win in tree.children {
            let Ok(cookie) = conn.get_property(false, win, name_atom, utf8_atom, 0, 1024) else {
                continue;
            };
            let Ok(prop) = cookie.reply() else {
                continue;
            };
            if std::str::from_utf8(&prop.value).ok() == Some(title) {
                let data = ClientMessageData::from([delete_atom, 0, 0, 0, 0]);
                let event = ClientMessageEvent::new(32, win, delete_atom, data);
                let _ = conn.send_event(false, win, EventMask::NO_EVENT, event);
                let _ = conn.flush();
            }
        }
    }
}
