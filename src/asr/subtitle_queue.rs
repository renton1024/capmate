//! Rolling subtitle display with live drafts and a guaranteed hold for
//! authoritative lines.
//!
//! The overlay has two rows:
//! * Row 1: the most recent authoritative (finalized) line, kept on screen for
//!   at least `MIN_LINE_HOLD` so short sentences never blink away.
//! * Row 2: the live hypothesis for the words being spoken right now, refreshed
//!   on every inference hop. It is never blocked by row 1's hold timer, so the
//!   subtitle stays in step with the audio instead of replaying stale lines.
//!
//! When speech stops, the last visible state stays for `IDLE_HOLD` before the
//! overlay clears.

use crate::asr::{align::is_duplicate_line, hallucination::is_suspicious};
use std::time::{Duration, Instant};

/// Every authoritative line stays visible for at least 3 seconds.
pub const MIN_LINE_HOLD: Duration = Duration::from_secs(3);
/// Keep the final subtitle visible after speech stops.
pub const IDLE_HOLD: Duration = Duration::from_secs(6);
/// The overlay always reserves room for two lines.
pub const MAX_VISIBLE_LINES: usize = 2;

#[derive(Clone, Debug)]
struct CommittedLine {
    text: String,
    shown_at: Instant,
}

#[derive(Default)]
pub struct SubtitleQueue {
    committed: Option<CommittedLine>,
    pending: Option<String>,
    draft: String,
    hold_until: Option<Instant>,
    last_render: String,
}

impl SubtitleQueue {
    pub fn clear(&mut self) {
        self.committed = None;
        self.pending = None;
        self.draft.clear();
        self.hold_until = None;
        self.last_render.clear();
    }

    /// Queue an authoritative (finalized) line. It replaces the visible
    /// committed line once that line has been shown for `MIN_LINE_HOLD`;
    /// until then it waits in `pending` without delaying the live draft.
    pub fn push_committed(&mut self, text: &str, now: Instant) -> Option<String> {
        let text = text.trim();
        // A finalized line is often a prefix of the live draft that produced
        // it, so only compare against other finalized lines here.
        if text.is_empty() || is_suspicious(text) || self.is_duplicate_committed(text) {
            return None;
        }
        self.draft.clear();
        self.hold_until = Some(now + IDLE_HOLD);
        if self.committed_expired(now) {
            self.committed = Some(CommittedLine {
                text: text.to_string(),
                shown_at: now,
            });
            self.pending = None;
        } else {
            self.pending = Some(text.to_string());
        }
        self.tick(now)
    }

    /// Update the live hypothesis. It always renders (unless it duplicates the
    /// committed line) so the viewer sees what is being said right now.
    pub fn set_draft(&mut self, text: &str, now: Instant) -> Option<String> {
        let text = text.trim();
        // A growing hypothesis shares a long prefix with the previous one;
        // fuzzy duplicate detection would freeze the live line. Only reject
        // degenerate loops/suspicious text and let `tick` hide a draft that
        // merely echoes the already-committed line.
        if text.is_empty() || is_suspicious(text) {
            return None;
        }
        let next = recent_sentences(text).to_string();
        if self.draft == next {
            return None;
        }
        self.draft = next;
        self.hold_until = Some(now + IDLE_HOLD);
        self.tick(now)
    }

    /// Advance timers, promoting pending lines and clearing expired subtitles.
    pub fn tick(&mut self, now: Instant) -> Option<String> {
        if self.pending.is_some() && self.committed_expired(now) {
            let text = self.pending.take().unwrap_or_default();
            self.committed = Some(CommittedLine {
                text,
                shown_at: now,
            });
        }
        if self.hold_until.is_some_and(|until| now >= until) {
            self.hold_until = None;
            self.committed = None;
            self.pending = None;
            self.draft.clear();
        }
        let mut parts: Vec<&str> = Vec::with_capacity(MAX_VISIBLE_LINES);
        if let Some(line) = &self.committed {
            parts.push(line.text.as_str());
        }
        if !self.draft.is_empty() && !parts.iter().any(|p| renders_same_line(p, &self.draft)) {
            parts.push(self.draft.as_str());
        }
        let next = parts.join("\n");
        if next == self.last_render {
            return None;
        }
        self.last_render = next.clone();
        Some(next)
    }

    fn committed_expired(&self, now: Instant) -> bool {
        self.committed
            .as_ref()
            .is_none_or(|line| now.duration_since(line.shown_at) >= MIN_LINE_HOLD)
    }

    fn is_duplicate_committed(&self, text: &str) -> bool {
        if let Some(committed) = &self.committed
            && is_duplicate_line(&committed.text, text)
        {
            return true;
        }
        self.pending
            .as_ref()
            .is_some_and(|pending| is_duplicate_line(pending, text))
    }
}

/// True when the draft carries no new text beyond the already-visible line.
/// A draft that *extends* the committed line must stay visible so the viewer
/// sees words as they are spoken.
fn renders_same_line(committed: &str, draft: &str) -> bool {
    let normalize = |s: &str| -> String {
        s.chars()
            .filter(|c| c.is_alphanumeric() || c.is_alphabetic())
            .flat_map(char::to_lowercase)
            .collect()
    };
    let a = normalize(committed);
    let b = normalize(draft);
    !a.is_empty() && (a == b || a.contains(&b))
}

/// Keep the live overlay focused on the sentence being spoken right now
/// instead of printing a growing 10-second paragraph that scrolls out of view.
fn recent_sentences(text: &str) -> &str {
    let chars: Vec<(usize, char)> = text.char_indices().collect();
    let mut starts = Vec::new();
    for (i, &(_, c)) in chars.iter().enumerate() {
        if matches!(c, '。' | '！' | '？' | '!' | '?' | '；' | ';') {
            starts.push(chars[i].0 + c.len_utf8());
        }
    }
    // Prefer the sentence currently being spoken. A hypothesis that ends with
    // punctuation has nothing after the last delimiter, so fall back to the
    // last complete sentence rather than returning an empty string.
    let start = starts
        .iter()
        .rev()
        .find(|&&pos| text[pos..].chars().count() >= 4)
        .copied()
        .or_else(|| starts.iter().rev().nth(1).copied())
        .unwrap_or(0);
    let tail = &text[start..];
    let len = tail.chars().count();
    if len > 60 {
        let drop = len - 60;
        let byte_drop = tail
            .char_indices()
            .nth(drop)
            .map(|(i, _)| i)
            .unwrap_or(tail.len());
        &tail[byte_drop..]
    } else {
        tail
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_only_recent_sentences_in_draft() {
        let s = "第一句很长的话。第二句也很长。第三句正在进行。";
        assert_eq!(recent_sentences(s), "第三句正在进行。");
        let s2 = "刚才的已经结束。现在正在说的这一句还没有标点";
        assert_eq!(recent_sentences(s2), "现在正在说的这一句还没有标点");
        let s3 = "已经确认的一句。现在正在说";
        assert_eq!(recent_sentences(s3), "现在正在说");
        // A hypothesis ending with punctuation must never collapse to empty.
        assert_eq!(recent_sentences("今天。"), "今天。");
        assert_eq!(
            recent_sentences("今天我们来测试字幕的实时性，看看能不能跟得上说话的速度。"),
            "今天我们来测试字幕的实时性，看看能不能跟得上说话的速度。"
        );
    }

    #[test]
    fn keeps_each_line_at_least_three_seconds() {
        let mut q = SubtitleQueue::default();
        let t0 = Instant::now();
        assert_eq!(
            q.push_committed("第一句话", t0).as_deref(),
            Some("第一句话")
        );
        assert_eq!(
            q.set_draft("第二句话正在说", t0 + Duration::from_millis(400))
                .as_deref(),
            Some("第一句话\n第二句话正在说")
        );
        // The next authoritative line arrives while the first is held; it must
        // not replace the first early, and the draft line clears until the
        // next utterance produces a fresh hypothesis.
        assert_eq!(
            q.push_committed("第二句话", t0 + Duration::from_millis(800))
                .as_deref(),
            Some("第一句话")
        );
        assert_eq!(q.tick(t0 + Duration::from_millis(2900)), None);
        assert_eq!(
            q.tick(t0 + Duration::from_millis(3400)).as_deref(),
            Some("第二句话")
        );
    }

    #[test]
    fn draft_updates_immediately_during_committed_hold() {
        let mut q = SubtitleQueue::default();
        let t0 = Instant::now();
        q.push_committed("刚才那一句", t0);
        assert_eq!(
            q.set_draft("现在说到这", t0 + Duration::from_millis(500))
                .as_deref(),
            Some("刚才那一句\n现在说到这")
        );
        assert_eq!(
            q.set_draft("现在说到这里了", t0 + Duration::from_millis(1000))
                .as_deref(),
            Some("刚才那一句\n现在说到这里了")
        );
    }

    #[test]
    fn growing_draft_is_never_frozen_by_prefix_similarity() {
        let mut q = SubtitleQueue::default();
        let t0 = Instant::now();
        q.push_committed("数据显示，尕海湿地的面积。", t0);
        assert_eq!(
            q.set_draft(
                "数据显示，尕海湿地的面积。今天我们来测试字幕的实时性",
                t0 + Duration::from_millis(500)
            )
            .as_deref(),
            Some("数据显示，尕海湿地的面积。\n今天我们来测试字幕的实时性")
        );
        assert_eq!(
            q.set_draft(
                "数据显示，尕海湿地的面积。今天我们来测试字幕的实时性，看看能不能跟上",
                t0 + Duration::from_millis(1000)
            )
            .as_deref(),
            Some("数据显示，尕海湿地的面积。\n今天我们来测试字幕的实时性，看看能不能跟上")
        );
    }

    #[test]
    fn suppresses_duplicates_and_loops() {
        let mut q = SubtitleQueue::default();
        let t0 = Instant::now();
        q.push_committed("今天测试实时字幕效果", t0);
        assert_eq!(
            q.push_committed("今天测试实时字幕效果", t0 + Duration::from_secs(4)),
            None
        );
        assert_eq!(
            q.push_committed("今天测试实时字幕效果。", t0 + Duration::from_secs(4)),
            None
        );
        assert_eq!(
            q.set_draft(
                "第一第一第一第一第一第一第一第一第一第一",
                t0 + Duration::from_secs(1)
            ),
            None
        );
    }

    #[test]
    fn clears_only_after_idle_hold() {
        let mut q = SubtitleQueue::default();
        let t0 = Instant::now();
        q.push_committed("最后一句话", t0);
        assert_eq!(q.tick(t0 + IDLE_HOLD - Duration::from_secs(1)), None);
        assert_eq!(q.tick(t0 + IDLE_HOLD).as_deref(), Some(""));
    }
}
