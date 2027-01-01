//! Stream captured BGRA frames into FFmpeg's libx264 encoder.
//! Uses `stream_time_ns` to keep a constant output frame rate, as recommended
//! by `pinray` (frame delivery is event-driven, not a fixed clock).

use crate::{capture::VideoPacket, config};

use anyhow::{Context, Result};
use crossbeam_channel::Receiver;
use ffmpeg_sidecar::command::FfmpegCommand;
use std::{
    io::Write,
    path::{Path, PathBuf},
    thread::JoinHandle,
    time::Duration,
};

pub type EncoderResult = (PathBuf, Option<(u32, u32)>);

pub struct VideoEncoding {
    pub fps: u32,
    pub crf: u32,
    pub preset: String,
}

pub fn spawn(
    output: PathBuf,
    frames: Receiver<VideoPacket>,
    encoding: VideoEncoding,
) -> JoinHandle<Result<EncoderResult>> {
    std::thread::Builder::new()
        .name("capmate-video-encoder".into())
        .spawn(move || run(&output, frames, &encoding))
        .expect("spawn video encoder thread")
}

fn run(
    output: &Path,
    frames: Receiver<VideoPacket>,
    encoding: &VideoEncoding,
) -> Result<EncoderResult> {
    let first = frames.recv_timeout(Duration::from_secs(10))?;
    let size = (first.width, first.height);
    if size.0 == 0 || size.1 == 0 {
        anyhow::bail!("invalid captured frame size");
    }

    let mut cmd = FfmpegCommand::new_with_path(config::ffmpeg_path());
    cmd.overwrite()
        .args([
            "-hide_banner",
            "-loglevel",
            "error",
            "-f",
            "rawvideo",
            "-pix_fmt",
            first.pix_fmt,
            "-s",
            &format!("{}x{}", size.0, size.1),
            "-r",
            &encoding.fps.to_string(),
            "-i",
            "pipe:0",
            "-an",
            "-c:v",
            "libx264",
            "-preset",
            &encoding.preset,
            "-crf",
            &encoding.crf.to_string(),
            "-pix_fmt",
            "yuv420p",
        ])
        .arg(output.as_os_str());

    let mut child = cmd.spawn().context("启动 FFmpeg 视频编码器失败")?;
    let mut stdin = child.take_stdin().context("FFmpeg 缺少 stdin 管道")?;

    let interval_ns = 1_000_000_000 / u64::from(encoding.fps);
    let mut next_due_ns: Option<i64> = None;
    let mut last_frame: Vec<u8> = Vec::new();
    let mut current = Some(first);

    while let Some(frame) = current {
        if (frame.width, frame.height) != size {
            tracing::warn!("ignoring resized frame; keeping original dimensions");
            current = frames.recv().ok();
            continue;
        }
        let due = next_due_ns.get_or_insert(frame.stream_time_ns);
        while frame.stream_time_ns >= *due {
            let pixels = if last_frame.is_empty() {
                &frame.pixels
            } else {
                &last_frame
            };
            stdin.write_all(pixels)?;
            *due += interval_ns as i64;
        }
        last_frame = frame.pixels;
        current = frames.recv().ok();
    }

    drop(stdin);
    let status = child.wait()?;
    if !status.success() {
        anyhow::bail!("FFmpeg 视频编码失败（退出码 {status:?}）");
    }
    Ok((output.to_path_buf(), Some(size)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::capture::VideoPacket;
    use crossbeam_channel::bounded;

    #[test]
    fn encoder_finalizes_when_senders_drop() {
        // CI does not bundle FFmpeg; the test only runs when the binary is present.
        if !crate::config::ffmpeg_path().is_file() {
            eprintln!("skipping encoder_finalizes_when_senders_drop: FFmpeg not present");
            return;
        }
        let dir = std::env::temp_dir().join(format!("capmate-encoder-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let output = dir.join("out.mp4");
        let (tx, rx) = bounded::<VideoPacket>(4);
        let encoding = VideoEncoding {
            fps: 10,
            crf: 28,
            preset: "ultrafast".into(),
        };
        let handle = spawn(output.clone(), rx, encoding);
        let mut ns = 0_i64;
        for _ in 0..10 {
            ns += 100_000_000;
            tx.send(VideoPacket {
                width: 64,
                height: 64,
                stream_time_ns: ns,
                pix_fmt: "bgra",
                pixels: vec![128; 64 * 64 * 4],
            })
            .unwrap();
        }
        // The encoder must see EOF and let FFmpeg finalize the moov atom.
        drop(tx);
        let (path, size) = handle.join().expect("encoder thread").unwrap();
        assert_eq!(path, output);
        assert_eq!(size, Some((64, 64)));
        assert!(std::fs::metadata(&output).unwrap().len() > 0);
        let _ = std::fs::remove_file(&output);
        let _ = std::fs::remove_dir(&dir);
    }
}
