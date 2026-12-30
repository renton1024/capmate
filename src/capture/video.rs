//! Capture a chosen display or window on a dedicated OS thread.

use crate::{
    capture::VideoPacket,
    state::{CaptureKind, CaptureOption, EventSink},
};
use anyhow::{Result, bail};
use crossbeam_channel::Sender;
use pinray::{CaptureEvent, CaptureSession, SourceId, VideoCaptureTarget};
use std::{
    sync::Arc,
    sync::atomic::{AtomicBool, Ordering},
    thread::JoinHandle,
    time::Duration,
};

pub fn spawn(
    option: CaptureOption,
    sink: EventSink,
    stop: Arc<AtomicBool>,
    out: Sender<VideoPacket>,
    fps: u32,
) -> JoinHandle<Result<()>> {
    std::thread::Builder::new()
        .name("capmate-video".into())
        .spawn(move || run(option, sink, stop, out, fps))
        .expect("spawn video thread")
}

fn run(
    option: CaptureOption,
    sink: EventSink,
    stop: Arc<AtomicBool>,
    out: Sender<VideoPacket>,
    fps: u32,
) -> Result<()> {
    let target = match option.kind {
        CaptureKind::Display => VideoCaptureTarget::Display(SourceId(option.id)),
        CaptureKind::Window => VideoCaptureTarget::Window(SourceId(option.id)),
    };
    let mut session = CaptureSession::builder()
        .video_target(target)
        .frame_rate(Some(fps))
        .build()?;
    session.start()?;
    sink.update(|s| s.status = "画面与音频录制中…".into());

    while !stop.load(Ordering::Relaxed) {
        match session.next_event(Some(Duration::from_millis(100)))? {
            CaptureEvent::Video(frame) => {
                let Some(pixels) = frame.to_tight_bytes() else {
                    continue;
                };
                let pix_fmt = match frame.pixel_format {
                    pinray::PixelFormat::Bgra8888 => "bgra",
                    pinray::PixelFormat::Rgba8888 => "rgba",
                    other => {
                        tracing::warn!(?other, "unsupported captured pixel format");
                        continue;
                    }
                };
                let packet = VideoPacket {
                    width: frame.width,
                    height: frame.height,
                    stream_time_ns: frame.stream_time_ns,
                    pix_fmt,
                    pixels,
                };
                if out.send(packet).is_err() {
                    break;
                }
            }
            CaptureEvent::Gap(gap) => {
                tracing::warn!(?gap, "video capture gap");
            }
            CaptureEvent::Audio(_) => {}
            CaptureEvent::End => break,
        }
    }

    session.stop()?;
    Ok(())
}

pub fn ensure_selected(option: &Option<CaptureOption>) -> Result<()> {
    match option {
        Some(o) if !o.id.is_empty() => Ok(()),
        _ => bail!("请先在界面中选择要录制的屏幕或窗口"),
    }
}
