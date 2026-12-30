//! Formatting helpers for transcript exports.

use crate::state::Segment;

fn clock(sec: f64, sep: char) -> String {
    let total = sec.max(0.0);
    let hours = (total / 3600.0).floor() as u64;
    let minutes = ((total % 3600.0) / 60.0).floor() as u64;
    let seconds = (total % 60.0).floor() as u64;
    let millis = ((total.fract()) * 1000.0).round() as u64;
    format!("{hours:02}:{minutes:02}:{seconds:02}{sep}{millis:03}")
}

pub fn plain_text(segments: &[Segment]) -> String {
    let mut out = String::new();
    for seg in segments {
        out.push_str(seg.text.trim());
        out.push('\n');
    }
    out
}

pub fn srt(segments: &[Segment]) -> String {
    let mut out = String::new();
    for (i, seg) in segments.iter().enumerate() {
        out.push_str(&format!(
            "{}\n{} --> {}\n{}\n\n",
            i + 1,
            clock(seg.start_sec, ','),
            clock(seg.end_sec, ','),
            seg.text.trim()
        ));
    }
    out
}

pub fn vtt(segments: &[Segment]) -> String {
    let mut out = String::from("WEBVTT\n\n");
    for seg in segments {
        out.push_str(&format!(
            "{} --> {}\n{}\n\n",
            clock(seg.start_sec, '.'),
            clock(seg.end_sec, '.'),
            seg.text.trim()
        ));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_srt_and_vtt() {
        let segs = vec![Segment {
            start_sec: 1.25,
            end_sec: 3.5,
            text: "你好".into(),
        }];
        assert!(srt(&segs).contains("00:00:01,250 --> 00:00:03,500"));
        assert!(vtt(&segs).contains("00:00:01.250 --> 00:00:03.500"));
        assert_eq!(plain_text(&segs), "你好\n");
    }
}
