//! Cross-platform drag support for borderless popup windows.
//!
//! macOS and Linux use GPUI's native `start_window_move`; Windows uses a
//! `WindowControlArea::Drag` hitbox that maps to `HTCAPTION`.

use gpui_kit::{prelude::*, *};

/// Make a borderless element draggable.
pub fn draggable(element: Div) -> Div {
    draggable_with_double_click(element, |_, _| {})
}

/// Make a borderless element draggable, and run `on_double_click` on a double
/// click instead of starting a drag on the second press.
pub fn draggable_with_double_click(
    element: Div,
    on_double_click: impl Fn(&mut Window, &mut App) + 'static,
) -> Div {
    element
        .window_control_area(WindowControlArea::Drag)
        .on_mouse_down(MouseButton::Left, move |event, window, cx| {
            if event.click_count >= 2 {
                on_double_click(window, cx);
            } else if event.click_count == 1 {
                window.start_window_move();
            }
        })
}
