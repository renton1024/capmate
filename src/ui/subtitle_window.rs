//! Always-on-top text-only subtitle overlay. No card, no background, no border:
//! only the subtitle glyphs are painted. Drag the text itself to move it.

use crate::{
    state::{GlobalUiState, UiState},
    ui::{SessionHandle, drag, native_close, theme},
};
use gpui_kit::*;

const WIDTH: f32 = 1040.;
const HEIGHT: f32 = 240.;
/// A single visual line uses at most ~68% of the overlay width, so long
/// captions wrap comfortably before reaching the screen edge.
const LINE_WIDTH_RATIO: f32 = 0.68;

pub fn open(cx: &mut App, _handle: SessionHandle) {
    let bounds = subtitle_bounds(cx);
    let options = WindowOptions {
        kind: WindowKind::PopUp,
        window_background: WindowBackgroundAppearance::Transparent,
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        titlebar: None,
        focus: false,
        show: true,
        is_resizable: false,
        is_movable: true,
        is_minimizable: false,
        app_owns_titlebar_drag: true,
        ..Default::default()
    };
    // Plain GPUI window: gpui_kit::open_window mounts gpui_component's Root
    // plugin, which forces an opaque theme background onto every window.
    cx.open_window(options, |_, cx| cx.new(SubtitleOverlay::new))
        .detach_and_log_err(cx);
}

fn subtitle_bounds(cx: &App) -> Bounds<Pixels> {
    let width = px(WIDTH);
    let height = px(HEIGHT);
    if let Some(display) = cx.primary_display() {
        let d = display.visible_bounds();
        let w = width.min(d.size.width - px(80.));
        let x = d.origin.x + (d.size.width - w) / 2.0;
        let y = d.origin.y + d.size.height - height - px(32.);
        Bounds {
            origin: point(x, y),
            size: size(w, height),
        }
    } else {
        Bounds {
            origin: point(px(100.), px(100.)),
            size: size(width, height),
        }
    }
}

struct SubtitleOverlay {
    state: Entity<UiState>,
    shadow_disabled: bool,
}

impl SubtitleOverlay {
    fn new(cx: &mut Context<Self>) -> Self {
        let state = cx.global::<GlobalUiState>().0.clone();
        cx.observe(&state, |_, _, cx| cx.notify()).detach();
        Self {
            state,
            shadow_disabled: false,
        }
    }
}

impl Render for SubtitleOverlay {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // The native NSWindow exists by the first render. Remove its shadow
        // once so the overlay is literally just floating text, no rectangle.
        if !self.shadow_disabled {
            self.shadow_disabled = true;
            native_close::disable_shadow_for_untitled();
        }
        let state = self.state.read(cx).clone();
        let text = state.subtitle.trim();
        if !state.subtitle_visible || text.is_empty() {
            return div().size_full();
        }
        div()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .pb_6()
            // Dragging the text itself moves the always-on-top overlay.
            .child(drag::draggable(subtitle_lines(&state)))
    }
}

/// Text only: no background, no border, no shadow, no padding. Reserve two
/// lines of height so short sentences never make the text jump vertically.
/// Each display line gets an explicit full width so GPUI can soft-wrap long
/// sentences instead of letting them run off the overlay's left/right edge.
fn subtitle_lines(state: &UiState) -> Div {
    let font = state.subtitle_font_size;
    let max_units = ((WIDTH * LINE_WIDTH_RATIO) / font).floor().max(8.0);
    let max_lines = ((HEIGHT - 40.0) / (font * 1.35)).floor() as usize;
    let mut display = layout_subtitle_lines(&state.subtitle, max_units);
    let max_lines = max_lines.max(1);
    if display.len() > max_lines {
        display.drain(..display.len() - max_lines);
    }
    let mut lines = div()
        .w_full()
        .flex()
        .flex_col()
        .gap_1()
        .min_h(px(font * 2.6))
        .justify_end()
        .cursor_grab();
    for line in display {
        lines = lines.child(
            div()
                .w_full()
                .text_center()
                .text_size(px(font))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(rgb(theme::TEXT))
                .child(line),
        );
    }
    lines
}

/// Lay out caption text into visual lines. Two independent triggers:
/// * A sentence-final mark (。！？；!?; and standalone `.`) always ends the
///   current line, even when the sentence is short.
/// * A line that reaches `max_units` wraps at the last clause punctuation in
///   its trailing 40%, or breaks hard when there is no punctuation at all.
pub(crate) fn layout_subtitle_lines(text: &str, max_units: f32) -> Vec<String> {
    let chars: Vec<char> = text.chars().collect();
    let mut out = Vec::new();
    let mut line: Vec<char> = Vec::new();
    let mut units = 0.0f32;
    for (i, &c) in chars.iter().enumerate() {
        if c == '\n' {
            flush_line(&mut out, &mut line);
            units = 0.0;
            continue;
        }
        line.push(c);
        units += char_units(c);
        if is_sentence_end(c, &chars, i) {
            flush_line(&mut out, &mut line);
            units = 0.0;
        } else if units >= max_units {
            let floor = (line.len() * 3 / 5).max(1);
            let split = (floor..line.len())
                .rev()
                .find(|&idx| is_clause_break(line[idx]))
                .map(|idx| idx + 1)
                .unwrap_or(line.len());
            let rest = line.split_off(split);
            flush_line(&mut out, &mut line);
            line = rest;
            units = line.iter().map(|&ch| char_units(ch)).sum();
        }
    }
    flush_line(&mut out, &mut line);
    out
}

fn flush_line(out: &mut Vec<String>, line: &mut Vec<char>) {
    let text: String = line.iter().collect::<String>().trim().to_string();
    line.clear();
    if !text.is_empty() {
        out.push(text);
    }
}

/// Full-width CJK takes 1 em; ASCII letters and digits take roughly 0.56 em.
fn char_units(c: char) -> f32 {
    if c.is_ascii() { 0.56 } else { 1.0 }
}

fn is_sentence_end(c: char, chars: &[char], i: usize) -> bool {
    match c {
        '。' | '！' | '？' | '；' | '!' | '?' | ';' => true,
        '.' => {
            let prev = i.checked_sub(1).and_then(|j| chars.get(j));
            let next = chars.get(i + 1);
            !matches!(prev, Some('0'..='9') | Some('.'))
                && !matches!(next, Some('0'..='9') | Some('.'))
        }
        _ => false,
    }
}

fn is_clause_break(c: char) -> bool {
    matches!(c, '，' | '、' | '：' | ',' | ':' | ' ' | '—' | '…')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[::core::prelude::v1::test]
    fn breaks_on_period_even_when_sentence_is_short() {
        assert_eq!(
            layout_subtitle_lines("第一句。第二句。", 26.0),
            vec!["第一句。", "第二句。"]
        );
        assert_eq!(
            layout_subtitle_lines("你好！今天怎么样？", 26.0),
            vec!["你好！", "今天怎么样？"]
        );
    }

    #[::core::prelude::v1::test]
    fn wraps_long_caption_at_punctuation() {
        let text =
            "今天我们来测试一下子幕的自动换行和停留时间，这句话比较长，希望它能够自动折成两行显示";
        let lines = layout_subtitle_lines(text, 25.0);
        assert!(lines.len() >= 2);
        assert!(lines.iter().all(|line| line.chars().count() <= 25));
        assert!(lines[0].ends_with('，'));
        assert_eq!(lines.concat().replace(' ', ""), text.replace(' ', ""));
    }

    #[::core::prelude::v1::test]
    fn wraps_long_caption_without_punctuation() {
        let text = "一二三四五六七八九十一二三四五六七八九十一二三四五六七八九十";
        let lines = layout_subtitle_lines(text, 20.0);
        assert_eq!(
            lines,
            vec![
                "一二三四五六七八九十一二三四五六七八九十",
                "一二三四五六七八九十"
            ]
        );
    }

    #[::core::prelude::v1::test]
    fn english_period_wraps_but_decimal_does_not() {
        assert_eq!(
            layout_subtitle_lines("Hello world. Next sentence.", 26.0),
            vec!["Hello world.", "Next sentence."]
        );
        assert_eq!(
            layout_subtitle_lines("版本 3.5 已发布。", 26.0),
            vec!["版本 3.5 已发布。"]
        );
    }

    #[::core::prelude::v1::test]
    fn keeps_short_caption_on_one_line() {
        assert_eq!(
            layout_subtitle_lines("今天测试字幕", 26.0),
            vec!["今天测试字幕"]
        );
    }

    #[::core::prelude::v1::test]
    fn honors_existing_newlines() {
        assert_eq!(
            layout_subtitle_lines("上一句。\n下一句", 26.0),
            vec!["上一句。", "下一句"]
        );
    }
}
