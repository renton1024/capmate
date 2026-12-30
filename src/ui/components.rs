//! Reusable visual primitives for the Capmate UI.

use crate::ui::theme;
use gpui_kit::*;
use gpui_kit_assets::IconName;

pub fn icon_badge(icon: IconName, fg: u32, bg: u32, size: f32) -> Div {
    let box_size = size + 14.0;
    div()
        .w(px(box_size))
        .h(px(box_size))
        .rounded(px(box_size / 2.6))
        .bg(rgb(bg))
        .flex()
        .items_center()
        .justify_center()
        .text_size(px(size))
        .text_color(rgb(fg))
        .child(icon)
}

pub fn pill(label: impl Into<String>, fg: u32, bg: u32) -> Div {
    div()
        .px_2()
        .py_0p5()
        .rounded_full()
        .bg(rgb(bg))
        .text_xs()
        .font_weight(FontWeight::MEDIUM)
        .text_color(rgb(fg))
        .child(label.into())
}

pub fn level_meter(level: f32, active: bool) -> Div {
    let bars = 14;
    let lit = (level * bars as f32).round() as usize;
    let mut row = div().flex().items_center().gap(px(3.));
    for i in 0..bars {
        let color = if !active {
            theme::BORDER
        } else if i < lit {
            if i >= 11 {
                theme::RECORD
            } else if i >= 8 {
                theme::WARN
            } else {
                theme::CYAN
            }
        } else {
            theme::SURFACE_HOVER
        };
        let height = 6.0 + (i as f32 / bars as f32) * 12.0;
        row = row.child(div().w(px(3.)).h(px(height)).rounded_full().bg(rgb(color)));
    }
    row
}

pub fn card() -> Div {
    div()
        .rounded(px(theme::RADIUS))
        .bg(rgb(theme::SURFACE))
        .border_1()
        .border_color(rgb(theme::BORDER))
}
