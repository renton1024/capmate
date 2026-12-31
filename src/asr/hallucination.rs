//! Guard against hallucinated captions and degenerate repetition loops.
//!
//! Large speech models are prone to inventing filler phrases ("Thank you for
//! watching", "字幕", "请订阅", repeated punctuation) when fed music, room tone
//! or UI sound effects, and can fall into token loops on long audio. These cheap
//! checks reject that output before it reaches the overlay or the transcript.

const FILLER_PHRASES: &[&str] = &[
    "thank you for watching",
    "thanks for watching",
    "thanks for watching!",
    "subscribe to my channel",
    "please subscribe",
    "like and subscribe",
    "see you next time",
    "subtitles by",
    "amara.org",
    "captions by",
    "感谢观看",
    "谢谢观看",
    "请订阅",
    "订阅我的频道",
    "点赞关注",
    "点击下方",
    "字幕由",
    "字幕组",
    "请点赞",
    "下期再见",
    "[音乐]",
    "(音乐)",
    "[掌声]",
    "[笑声]",
    "(applause)",
    "[applause]",
    "(laughter)",
    "[laughter]",
    "[music]",
    "(music)",
    "♪",
    "♫",
];

/// Reject obviously hallucinated or degenerate ASR output.
pub fn is_suspicious(text: &str) -> bool {
    let normalized: String = text
        .chars()
        .filter(|c| c.is_alphanumeric() || c.is_alphabetic())
        .flat_map(char::to_lowercase)
        .collect();
    if normalized.is_empty() {
        return true;
    }

    // A single repeated character (e.g. "。。。。", "-----") is never speech.
    let mut unique = normalized.chars();
    let first = unique.next();
    if first.is_some() && unique.all(|c| Some(c) == first) && normalized.chars().count() >= 3 {
        return true;
    }

    let lower = text.to_lowercase();
    if FILLER_PHRASES.iter().any(|phrase| lower.contains(phrase)) {
        return true;
    }
    if has_repetition(&normalized) {
        return true;
    }

    // A 28 s utterance cannot produce a whole article.
    let cjk = normalized.chars().filter(|c| is_cjk(*c)).count();
    let other = normalized.chars().count() - cjk;
    cjk > 120 || other > 220
}

/// Detect autoregressive repetition loops ("第一,第一,第一,..." or
/// a phrase repeated many times in one short window).
fn has_repetition(normalized: &str) -> bool {
    let chars: Vec<char> = normalized.chars().collect();
    if chars.len() < 16 {
        return false;
    }
    // Consecutive repeats of a 2..8 char unit.
    for unit in 2..=8 {
        for start in 0..=chars.len().saturating_sub(unit * 3) {
            let window = &chars[start..start + unit];
            let mut count = 1;
            let mut pos = start + unit;
            while pos + unit <= chars.len() && &chars[pos..pos + unit] == window {
                count += 1;
                pos += unit;
            }
            if count >= 3 {
                return true;
            }
        }
    }
    // A whole clause echoed twice inside one window is never genuine speech.
    const CLAUSE: usize = 12;
    if chars.len() >= CLAUSE * 2 {
        for start in 0..=(chars.len() - CLAUSE) {
            let needle = &chars[start..start + CLAUSE];
            for next in (start + CLAUSE)..=(chars.len() - CLAUSE) {
                if &chars[next..next + CLAUSE] == needle {
                    return true;
                }
            }
        }
    }
    false
}

fn is_cjk(c: char) -> bool {
    ('\u{3400}'..='\u{9fff}').contains(&c) || ('\u{f900}'..='\u{faff}').contains(&c)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_hallucinated_filler() {
        assert!(is_suspicious(""));
        assert!(is_suspicious("... 。。。"));
        assert!(is_suspicious("Thank you for watching!"));
        assert!(is_suspicious("感谢观看，请订阅"));
        assert!(is_suspicious("[音乐]"));
        assert!(is_suspicious(
            "一二三四五六七八九十一二三四五六七八九十一二三四五六七八九十一二三四五六七八九十"
        ));
        assert!(is_suspicious("第一第一第一第一第一第一第一第一第一第一"));
    }

    #[test]
    fn accepts_real_speech() {
        assert!(!is_suspicious("今天天气不错，我们开始录制吧"));
        assert!(!is_suspicious("Hello, this is a live test."));
        assert!(!is_suspicious("嗯"));
    }
}
