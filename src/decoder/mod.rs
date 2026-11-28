//! # SONAR — Audio Decoding Subsystem
//!
//! Provides multi-format audio file decoding and PCM extraction using
//! application-owned data representations. The decoding library (Symphonia)
//! is strictly isolated behind this module boundary.
//!
//! ## Supported Formats (S3)
//! - WAV (PCM)
//! - MP3 (MPEG Audio)
//! - FLAC
//! - OGG/Vorbis
//!
//! ## Architecture
//! - `error` — application-owned decoder error types.
//! - `pcm` — application-owned PCM data representation.
//! - `metadata` — container, codec, and tag information.
//! - `source` — file opening and media source abstraction.
//! - `format` — container probing and track selection.
//! - `stream` — incremental packet decoding and PCM extraction.

pub mod error;
pub mod format;
pub mod metadata;
pub mod pcm;
pub mod source;
pub mod stream;

pub use error::DecoderError;
pub use format::probe_file_metadata;
pub use metadata::{AudioFileMetadata, AudioTags, CodecType, ContainerType, TrackInfo};
pub use pcm::{PcmChunk, PcmFormat};
pub use stream::{AudioDecoder, FileDecoder};

use std::path::Path;

/// Inspects an audio file and returns its container, track parameters, and metadata.
///
/// # Errors
/// Returns a [`DecoderError`] if the file cannot be opened, is empty, uses an
/// unsupported container or codec, or contains invalid stream parameters.
pub fn inspect_file<P: AsRef<Path>>(path: P) -> Result<AudioFileMetadata, DecoderError> {
    format::probe_file_metadata(path.as_ref())
}

/// Opens an audio file for incremental chunk-by-chunk PCM decoding.
///
/// # Errors
/// Returns a [`DecoderError`] if container probing or decoder initialization fails.
pub fn open_decoder<P: AsRef<Path>>(path: P) -> Result<FileDecoder, DecoderError> {
    FileDecoder::open(path.as_ref())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs::File;
    use std::io::Write;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn unique_temp_path(suffix: &str) -> std::path::PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        std::env::temp_dir().join(format!("sonar_s3_test_{nanos}_{suffix}"))
    }

    fn generate_pcm_wav(sample_rate: u32, channels: u16, num_frames: u32, freq_hz: f32) -> Vec<u8> {
        let bits_per_sample: u16 = 16;
        let block_align = channels * (bits_per_sample / 8);
        let byte_rate = sample_rate * u32::from(block_align);
        let data_size = num_frames * u32::from(block_align);
        let riff_size = 36 + data_size;

        let mut buf = Vec::with_capacity((44 + data_size) as usize);
        buf.extend_from_slice(b"RIFF");
        buf.extend_from_slice(&riff_size.to_le_bytes());
        buf.extend_from_slice(b"WAVE");
        buf.extend_from_slice(b"fmt ");
        buf.extend_from_slice(&16u32.to_le_bytes());
        buf.extend_from_slice(&1u16.to_le_bytes());
        buf.extend_from_slice(&channels.to_le_bytes());
        buf.extend_from_slice(&sample_rate.to_le_bytes());
        buf.extend_from_slice(&byte_rate.to_le_bytes());
        buf.extend_from_slice(&block_align.to_le_bytes());
        buf.extend_from_slice(&bits_per_sample.to_le_bytes());
        buf.extend_from_slice(b"data");
        buf.extend_from_slice(&data_size.to_le_bytes());

        for frame in 0..num_frames {
            let t = frame as f32 / sample_rate as f32;
            let sample_f32 = (2.0 * std::f32::consts::PI * freq_hz * t).sin();
            let sample_i16 = (sample_f32 * 32767.0) as i16;
            for _ in 0..channels {
                buf.extend_from_slice(&sample_i16.to_le_bytes());
            }
        }
        buf
    }

    #[test]
    fn test_inspect_valid_wav_file() {
        let path = unique_temp_path("valid.wav");
        let wav_bytes = generate_pcm_wav(44100, 2, 4410, 440.0);
        std::fs::write(&path, wav_bytes).unwrap();

        let meta = inspect_file(&path).expect("WAV inspection should succeed");
        let _ = std::fs::remove_file(&path);

        assert_eq!(meta.container, ContainerType::Wav);
        assert_eq!(meta.track.codec, CodecType::Pcm);
        assert_eq!(meta.track.sample_rate, 44100);
        assert_eq!(meta.track.channels, 2);
        assert_eq!(meta.track.bit_depth, Some(16));
        assert_eq!(meta.track.channel_layout.as_deref(), Some("Stereo"));
        assert_eq!(meta.total_frames, Some(4410));
        assert!(meta.duration_seconds.is_some());
        assert!((meta.duration_seconds.unwrap() - 0.1).abs() < 1e-4);
    }

    #[test]
    fn test_incremental_wav_decoding_pipeline() {
        let path = unique_temp_path("sine440.wav");
        // 44100 Hz, stereo, 1 second = 44100 frames
        let wav_bytes = generate_pcm_wav(44100, 2, 44100, 440.0);
        std::fs::write(&path, wav_bytes).unwrap();

        let mut decoder = open_decoder(&path).expect("Decoder should open valid WAV");
        assert_eq!(decoder.format().sample_rate, 44100);
        assert_eq!(decoder.format().channels, 2);

        let mut total_decoded_frames = 0;
        let mut chunk_count = 0;

        while let Some(chunk) = decoder.next_chunk().expect("Decoding should succeed") {
            assert!(chunk.samples_are_finite());
            assert_eq!(chunk.format.sample_rate, 44100);
            assert_eq!(chunk.format.channels, 2);
            assert_eq!(chunk.samples.len(), chunk.frames * 2);
            assert_eq!(chunk.start_frame, total_decoded_frames as u64);

            total_decoded_frames += chunk.frames;
            chunk_count += 1;
        }

        let _ = std::fs::remove_file(&path);

        assert!(chunk_count >= 1);
        assert_eq!(total_decoded_frames, 44100);
    }

    #[test]
    fn test_inspect_empty_file_fails_gracefully() {
        let path = unique_temp_path("empty.wav");
        File::create(&path).unwrap();

        let res = inspect_file(&path);
        let _ = std::fs::remove_file(&path);

        assert!(matches!(res, Err(DecoderError::EmptyFile(_))));
    }

    #[test]
    fn test_inspect_unsupported_garbage_fails_gracefully() {
        let path = unique_temp_path("garbage.xyz");
        let mut f = File::create(&path).unwrap();
        f.write_all(b"THIS IS NOT A VALID AUDIO CONTAINER FORMAT")
            .unwrap();
        drop(f);

        let res = inspect_file(&path);
        let _ = std::fs::remove_file(&path);

        assert!(matches!(res, Err(DecoderError::UnsupportedContainer(_))));
    }
}
