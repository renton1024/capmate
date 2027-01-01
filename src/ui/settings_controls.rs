//! Reusable form primitives for the settings window.

use crate::ui::{components, theme};
use gpui_kit::{
    component::{button::Button, switch::Switch},
    prelude::FluentBuilder,
    *,
};
use gpui_kit_assets::IconName;

pub fn section(title: &str, caption: &str, content: Div) -> Div {
    components::card()
        .p(px(10.))
        .flex_shrink_0()
        .flex()
        .flex_col()
        .gap_2p5()
        .child(
            div()
                .flex()
                .flex_col()
                .gap_0p5()
                .child(
                    div()
                        .text_sm()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(title.to_string()),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(rgb(theme::MUTED))
                        .child(caption.to_string()),
                ),
        )
        .child(content.flex_shrink_0())
}

pub fn toggle_row(
    id: &'static str,
    label: &str,
    hint: &str,
    checked: bool,
    on_click: impl Fn(&bool, &mut Window, &mut App) + 'static,
) -> Div {
    div()
        .flex()
        .flex_shrink_0()
        .items_center()
        .justify_between()
        .gap_3()
        .child(
            div()
                .flex()
                .flex_col()
                .gap_0p5()
                .flex_1()
                .overflow_hidden()
                .child(
                    div()
                        .text_xs()
                        .text_color(rgb(theme::TEXT))
                        .child(label.to_string()),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(rgb(theme::MUTED))
                        .child(hint.to_string()),
                ),
        )
        .child(
            Switch::new(id)
                .checked(checked)
                .color(rgb(theme::ACCENT))
                .on_click(on_click),
        )
}

pub fn choice_row<T: Clone + Eq + 'static>(
    label: &str,
    items: Vec<(T, &'static str)>,
    value: T,
    on_click: impl Fn(T) + Clone + 'static,
) -> Div {
    let mut row = div().flex().flex_shrink_0().flex_col().gap_1_5();
    row = row.child(
        div()
            .text_xs()
            .text_color(rgb(theme::TEXT_SUB))
            .child(label.to_string()),
    );
    // GPUI's flex_wrap produces stretched rows and overlapping line boxes in
    // scrollable containers; keep the small option set on a single row.
    let mut chips = div().flex().items_center().gap_2();
    for (idx, (item, title)) in items.iter().enumerate() {
        let selected = *item == value;
        let apply = on_click.clone();
        let target = item.clone();
        chips = chips.child(
            div()
                .id(SharedString::from(format!("{label}-{idx}")))
                .flex_shrink_0()
                .px_2p5()
                .py_1()
                .rounded(px(8.))
                .bg(rgb(if selected {
                    theme::ACCENT_SOFT
                } else {
                    theme::SURFACE_ALT
                }))
                .border_1()
                .border_color(rgb(if selected {
                    theme::ACCENT
                } else {
                    theme::BORDER
                }))
                .cursor_pointer()
                .on_click(move |_, _, _| apply(target.clone()))
                .text_xs()
                .text_color(rgb(if selected {
                    theme::TEXT
                } else {
                    theme::TEXT_SUB
                }))
                .child((*title).to_string()),
        );
    }
    row.child(chips)
}

/// Mutually exclusive check-style option row (radio semantics, checkbox look).
pub fn check_row(
    id: &'static str,
    label: &str,
    hint: &str,
    checked: bool,
    on_click: impl Fn(&gpui_kit::ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    div()
        .id(id)
        .flex()
        .flex_shrink_0()
        .items_center()
        .gap_2p5()
        .px_2p5()
        .py_1()
        .rounded(px(9.))
        .bg(rgb(if checked {
            theme::ACCENT_SOFT
        } else {
            theme::SURFACE_ALT
        }))
        .border_1()
        .border_color(rgb(if checked {
            theme::ACCENT
        } else {
            theme::BORDER
        }))
        .cursor_pointer()
        .on_click(on_click)
        .child(
            div()
                .w(px(16.))
                .h(px(16.))
                .flex_shrink_0()
                .rounded(px(4.))
                .bg(rgb(if checked {
                    theme::ACCENT
                } else {
                    theme::CANVAS
                }))
                .border_1()
                .border_color(rgb(if checked {
                    theme::ACCENT
                } else {
                    theme::BORDER
                }))
                .flex()
                .items_center()
                .justify_center()
                .text_xs()
                .font_weight(FontWeight::BOLD)
                .text_color(rgb(0xFFFFFF))
                .when(checked, |this| this.child("✓")),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .gap_0p5()
                .min_w(px(0.))
                .child(
                    div()
                        .text_xs()
                        .text_color(rgb(if checked {
                            theme::TEXT
                        } else {
                            theme::TEXT_SUB
                        }))
                        .child(label.to_string()),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(rgb(theme::MUTED))
                        .child(hint.to_string()),
                ),
        )
}

pub fn action_button(
    id: &'static str,
    icon: IconName,
    label: &str,
    on_click: impl Fn(&gpui_kit::ClickEvent, &mut Window, &mut App) + 'static,
) -> Button {
    Button::new(id)
        .icon(icon)
        .label(label.to_string())
        .on_click(on_click)
}
