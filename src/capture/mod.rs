//! Cross-platform display/window enumeration and frame capture via `pinray`.

pub mod sources;
pub mod video;

/// Tightly packed video frame with a monotonic capture timestamp.
pub struct VideoPacket {
    pub width: u32,
    pub height: u32,
    pub stream_time_ns: i64,
    /// FFmpeg `rawvideo` pixel format name matching `pixels` ("bgra" or "rgba").
    pub pix_fmt: &'static str,
    pub pixels: Vec<u8>,
}
