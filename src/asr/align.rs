//! Alignment helpers for streaming ASR transcripts.

/// Remove text at the start of `incoming` that repeats the tail of `existing`.
/// Long utterances split at a pause can otherwise decode the same clause twice
/// around the boundary.
pub fn dedupe_overlap(existing: &str, incoming: &str) -> String {
    let a: Vec<char> = existing.chars().collect();
    let b: Vec<char> = incoming.chars().collect();
    let max_n = a.len().min(b.len()).min(60);
    for n in (6..=max_n).rev() {
        let suffix = &a[a.len() - n..];
        if meaningful_chars(&suffix.iter().collect::<String>()) < 4 {
            continue;
        }
        for pos in 0..=2.min(b.len() - n) {
            if &b[pos..pos + n] == suffix {
                return b[pos + n..].iter().collect();
            }
        }
    }
    incoming.to_string()
}

/// Detect the same sentence being emitted more than once (e.g. identical
/// punctuation variants, a slightly truncated echo, or an overlapping final
/// decode). Only near-identical lines are considered duplicates so genuinely
/// new short continuations are never dropped.
pub fn is_duplicate_line(existing: &str, incoming: &str) -> bool {
    let a = normalize(existing);
    let b = normalize(incoming);
    let la = a.chars().count();
    let lb = b.chars().count();
    if la == 0 || lb == 0 {
        return false;
    }
    if a == b {
        return true;
    }
    let min = la.min(lb);
    if min < 8 {
        return false;
    }
    let ac: Vec<char> = a.chars().collect();
    let bc: Vec<char> = b.chars().collect();
    let prefix = ac.iter().zip(&bc).take_while(|(x, y)| x == y).count();
    let suffix = ac
        .iter()
        .rev()
        .zip(bc.iter().rev())
        .take_while(|(x, y)| x == y)
        .count();
    let threshold = (min as f32 * 0.85) as usize;
    if prefix + suffix >= threshold.max(8) {
        return true;
    }
    (a.contains(&b) && lb >= (la as f32 * 0.85) as usize)
        || (b.contains(&a) && la >= (lb as f32 * 0.85) as usize)
}

fn normalize(s: &str) -> String {
    s.chars()
        .filter(|c| c.is_alphanumeric() || c.is_alphabetic())
        .flat_map(char::to_lowercase)
        .collect()
}

/// Count characters that carry meaning (letters, digits, CJK), ignoring
/// punctuation and whitespace.
pub fn meaningful_chars(s: &str) -> usize {
    s.chars()
        .filter(|c| c.is_alphanumeric() || ('\u{3400}'..='\u{9fff}').contains(c))
        .count()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dedupes_split_boundary() {
        assert_eq!(
            dedupe_overlap("今天测试实时字幕效果", "实时字幕效果很好"),
            "很好"
        );
        assert_eq!(
            dedupe_overlap("今天测试", "完全不同的内容"),
            "完全不同的内容"
        );
        assert_eq!(meaningful_chars("你好，。！"), 2);
    }

    #[test]
    fn detects_duplicate_lines() {
        assert!(is_duplicate_line("今天测试字幕效果", "今天测试字幕效果。"));
        assert!(is_duplicate_line(
            "你好，这是系统播放声音的录制与转写验证。",
            "你好这是系统播放声音的录制与转写验证"
        ));
        assert!(!is_duplicate_line("你好", "你好吗"));
        assert!(!is_duplicate_line("今天测试字幕效果", "明天再测一次"));
    }
}
