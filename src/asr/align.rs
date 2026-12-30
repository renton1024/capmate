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
}
