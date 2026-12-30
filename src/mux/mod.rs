//! Media encoding: live H.264 video piped to FFmpeg, PCM WAV audio, and final
//! audio/video muxing into a single MP4 file.

pub mod finalize;
pub mod video_encoder;
pub mod wav_writer;
