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

/// Short authoritative lines stay visible for at least 4 seconds; longer
/// sentences get proportionally more reading time (up to 12 seconds).
pub const MIN_LINE_HOLD: Duration = Duration::from_secs(4);
/// Keep the final subtitle visible after speech stops.
pub const IDLE_HOLD: Duration = Duration::from_secs(15);

/// Reading-time hold for a committed line, scaled by its length.
pub fn min_line_hold(text: &str) -> Duration {
    let chars = text.chars().count();
    Duration::from_secs_f64((chars as f64 / 3.5).clamp(MIN_LINE_HOLD.as_secs_f64(), 12.0))
}

/// Maximum logical rows shown at once: committed line plus up to two draft
/// sentences (a sentence-final mark starts a new row).
pub const MAX_VISIBLE_LINES: usize = 3;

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
        let next = recent_sentences(text);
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
            self.hold_until = Some(now + IDLE_HOLD);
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
        // A period inside the live hypothesis must start a new row while the
        // completed sentence stays visible above it. Skip any draft row that
        // merely repeats an already-visible committed line.
        for draft_line in self.draft.lines() {
            let draft_line = draft_line.trim();
            if draft_line.is_empty() {
                continue;
            }
            if parts.iter().any(|p| renders_same_line(p, draft_line)) {
                continue;
            }
            parts.push(draft_line);
            if parts.len() >= MAX_VISIBLE_LINES {
                break;
            }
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
            .is_none_or(|line| now.duration_since(line.shown_at) >= min_line_hold(&line.text))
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

/// Keep the last two sentences of the live hypothesis, inserting a newline at
/// every sentence-final mark. A period therefore starts a new subtitle row
/// while the completed sentence stays visible above instead of disappearing.
fn recent_sentences(text: &str) -> String {
    let chars: Vec<(usize, char)> = text.char_indices().collect();
    let mut ends = Vec::new();
    for (i, &(_, c)) in chars.iter().enumerate() {
        if is_sentence_final(c) {
            ends.push(chars[i].0 + c.len_utf8());
        }
    }
    // Count non-empty sentence fragments. A hypothesis ending with a period
    // has no trailing unfinished fragment, so keep the last two *non-empty*
    // sentences in both cases.
    let trailing_punct = text
        .trim_end()
        .chars()
        .last()
        .is_some_and(is_sentence_final);
    let sentences = ends.len() + usize::from(!trailing_punct);
    let start = if sentences <= 2 {
        0
    } else {
        ends.get(sentences - 3).copied().unwrap_or(0)
    };
    let tail = &text[start..];
    let len = tail.chars().count();
    let tail = if len > 60 {
        let byte_drop = tail
            .char_indices()
            .nth(len - 60)
            .map(|(i, _)| i)
            .unwrap_or(tail.len());
        &tail[byte_drop..]
    } else {
        tail
    };
    let mut out = String::with_capacity(tail.len() + 2);
    for (i, c) in tail.char_indices() {
        out.push(c);
        if is_sentence_final(c) {
            let rest = &tail[i + c.len_utf8()..];
            if !rest.is_empty() && !rest.chars().next().is_some_and(char::is_whitespace) {
                out.push('\n');
            }
        }
    }
    out
}

fn is_sentence_final(c: char) -> bool {
    matches!(c, '。' | '！' | '？' | '；' | '!' | '?' | ';')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_two_recent_sentences_in_draft() {
        let s = "第一句很长的话。第二句也很长。第三句正在进行。";
        assert_eq!(recent_sentences(s), "第二句也很长。\n第三句正在进行。");
        assert_eq!(
            recent_sentences("第一句。第二句也很长。第三句正在进行"),
            "第二句也很长。\n第三句正在进行"
        );
        let s2 = "刚才的已经结束。现在正在说的这一句还没有标点";
        assert_eq!(
            recent_sentences(s2),
            "刚才的已经结束。\n现在正在说的这一句还没有标点"
        );
        let s3 = "已经确认的一句。现在正在说";
        assert_eq!(recent_sentences(s3), "已经确认的一句。\n现在正在说");
        // A hypothesis ending with punctuation must never collapse to empty.
        assert_eq!(recent_sentences("今天。"), "今天。");
        assert_eq!(
            recent_sentences("今天我们来测试字幕的实时性，看看能不能跟得上说话的速度。"),
            "今天我们来测试字幕的实时性，看看能不能跟得上说话的速度。"
        );
    }

    #[test]
    fn period_in_draft_starts_a_new_row_without_duplicating_committed() {
        let mut q = SubtitleQueue::default();
        let t0 = Instant::now();
        q.push_committed("第一句。", t0);
        assert_eq!(
            q.set_draft("第一句。第二句正在说", t0 + Duration::from_millis(500))
                .as_deref(),
            Some("第一句。\n第二句正在说")
        );
        assert_eq!(
            q.set_draft("第一句。第二句也说完了。", t0 + Duration::from_millis(1000))
                .as_deref(),
            Some("第一句。\n第二句也说完了。")
        );
    }

    #[test]
    fn keeps_each_line_at_least_four_seconds() {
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
        assert_eq!(q.tick(t0 + Duration::from_millis(3900)), None);
        assert_eq!(
            q.tick(t0 + Duration::from_millis(4400)).as_deref(),
            Some("第二句话")
        );
    }

    #[test]
    fn long_line_gets_longer_reading_time() {
        let text = "今天我们来测试一下子幕的自动换行和停留时间，希望长句在屏幕上有足够的阅读时间。";
        assert!(min_line_hold(text) >= Duration::from_secs(10));
        let mut q = SubtitleQueue::default();
        let t0 = Instant::now();
        q.push_committed(text, t0);
        assert_eq!(
            q.push_committed("下一句", t0 + Duration::from_secs(6)),
            None
        );
        assert_eq!(q.tick(t0 + Duration::from_secs(8)), None);
        assert_eq!(
            q.tick(t0 + Duration::from_secs(12)).as_deref(),
            Some("下一句")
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

    /// Deterministic stand-in for the ASR stream: feed progressively growing
    /// hypotheses every 0.5 s and check both the queue output and the visual
    /// line layout at each step, with no audio capture or live recording.
    #[test]
    fn simulated_asr_timeline_wraps_on_period_and_length() {
        use crate::ui::subtitle_window::layout_subtitle_lines;

        let max_units = 27.0; // 26 px font on the 1040 px overlay
        let mut q = SubtitleQueue::default();
        let t0 = Instant::now();
        let frames: &[(u64, &str)] = &[
            (0, "今天天气很好"),
            (500, "今天天气很好。"),
            (1000, "今天天气很好。我们来测试字幕换行"),
            (1500, "今天天气很好。我们来测试字幕换行效果。"),
        ];
        let mut rendered = String::new();
        for &(ms, hypothesis) in frames {
            if let Some(next) = q.set_draft(hypothesis, t0 + Duration::from_millis(ms)) {
                rendered = next;
            }
            let lines = layout_subtitle_lines(&rendered, max_units);
            assert!(!lines.is_empty(), "frame {ms}");
            assert!(
                lines
                    .iter()
                    .all(|l| l.chars().count() <= max_units as usize),
                "frame {ms}: {lines:?}"
            );
        }
        // A period starts a new row while the completed sentence stays above.
        assert_eq!(rendered, "今天天气很好。\n我们来测试字幕换行效果。");
        assert_eq!(layout_subtitle_lines(&rendered, max_units).len(), 2);

        // Commit the first sentence, then let a long hypothesis grow.
        q.push_committed("今天天气很好。", t0 + Duration::from_millis(2000));
        let long_hypothesis = "今天天气很好。我们来测试字幕换行效果。这句话比较长，中间还有逗号，但是超过一定长度之后也应该自动折成两行显示";
        let next = q
            .set_draft(long_hypothesis, t0 + Duration::from_millis(2500))
            .expect("long hypothesis should render");
        let lines = layout_subtitle_lines(&next, max_units);
        assert_eq!(lines.len(), 4, "expected period + length wraps: {lines:?}");
        assert!(
            lines
                .iter()
                .all(|l| l.chars().count() <= max_units as usize)
        );
        assert_eq!(lines[0], "今天天气很好。");
        assert_eq!(lines[1], "我们来测试字幕换行效果。");
        assert_eq!(
            format!("{}{}", lines[2], lines[3]),
            "这句话比较长，中间还有逗号，但是超过一定长度之后也应该自动折成两行显示"
        );

        // Authoritative hold is length-based; overlay clears after idle hold.
        assert_eq!(q.tick(t0 + Duration::from_millis(5500)), None);
        assert_eq!(
            q.tick(t0 + Duration::from_millis(2500) + IDLE_HOLD)
                .as_deref(),
            Some("")
        );
    }
}
