//! # SONAR — Application-Owned PCM Representation
//!
//! Defines the PCM data model consumed by downstream subsystems (playback, FFT).
//! All samples are normalized 32-bit floating-point in interleaved channel order.
//!
//! ## Channel Ordering
//! - Mono: `[M]`
//! - Stereo: `[L, R, L, R, ...]`
//! - Surround: standard interleaved order per channel count.
//!
//! ## Sample Validity
//! All emitted samples must be finite (no NaN or Infinity). No silent clamping
//! is applied; clipping policy is the responsibility of the downstream consumer
//! (S4 playback engine).

use std::fmt;

/// Describes the format of a decoded PCM audio stream.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PcmFormat {
    /// Sample rate in Hz (e.g., 44100, 48000).
    pub sample_rate: u32,
    /// Number of interleaved audio channels.
    pub channels: u16,
}

impl PcmFormat {
    /// Creates a new [`PcmFormat`] with the given sample rate and channel count.
    #[must_use]
    pub fn new(sample_rate: u32, channels: u16) -> Self {
        Self {
            sample_rate,
            channels,
        }
    }

    /// Returns the number of bytes per frame for the f32 interleaved
    /// representation.
    #[must_use]
    pub fn bytes_per_frame(&self) -> usize {
        self.channels as usize * std::mem::size_of::<f32>()
    }
}

impl fmt::Display for PcmFormat {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} Hz, {} ch", self.sample_rate, self.channels)
    }
}

/// A contiguous chunk of decoded PCM audio samples.
///
/// ## Invariants
/// - `samples.len() == frames * (format.channels as usize)`
/// - All values in `samples` are finite f32.
/// - `start_frame` counts only successfully emitted frames from stream start.
#[derive(Debug, Clone, PartialEq)]
pub struct PcmChunk {
    /// Format descriptor for this chunk's audio data.
    pub format: PcmFormat,
    /// Interleaved f32 samples. Length must equal `frames * channels`.
    pub samples: Vec<f32>,
    /// Number of audio frames in this chunk.
    pub frames: usize,
    /// Cumulative frame offset from the beginning of the stream, counting
    /// only successfully emitted frames.
    pub start_frame: u64,
}

impl PcmChunk {
    /// Constructs a new [`PcmChunk`], validating the sample count invariant.
    ///
    /// # Returns
    /// `None` if `frames * channels` overflows or does not match
    /// `samples.len()`.
    pub fn new(
        format: PcmFormat,
        samples: Vec<f32>,
        frames: usize,
        start_frame: u64,
    ) -> Option<Self> {
        let expected = frames.checked_mul(format.channels as usize)?;
        if samples.len() != expected {
            return None;
        }
        Some(Self {
            format,
            samples,
            frames,
            start_frame,
        })
    }

    /// Returns `true` if all samples are finite (no NaN or Infinity).
    #[must_use]
    pub fn samples_are_finite(&self) -> bool {
        self.samples.iter().all(|s| s.is_finite())
    }

    /// Returns the duration of this chunk in seconds.
    #[must_use]
    pub fn duration_seconds(&self) -> f64 {
        if self.format.sample_rate == 0 {
            return 0.0;
        }
        self.frames as f64 / self.format.sample_rate as f64
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_pcm_format_creation() {
        let fmt = PcmFormat::new(44100, 2);
        assert_eq!(fmt.sample_rate, 44100);
        assert_eq!(fmt.channels, 2);
        assert_eq!(fmt.bytes_per_frame(), 8);
        assert_eq!(fmt.to_string(), "44100 Hz, 2 ch");
    }

    #[test]
    fn test_pcm_chunk_valid_construction() {
        let fmt = PcmFormat::new(44100, 2);
        let samples = vec![0.0_f32; 2048]; // 1024 frames * 2 channels
        let chunk = PcmChunk::new(fmt, samples, 1024, 0);
        assert!(chunk.is_some());
        let chunk = chunk.unwrap();
        assert_eq!(chunk.frames, 1024);
        assert_eq!(chunk.start_frame, 0);
        assert!(chunk.samples_are_finite());
    }

    #[test]
    fn test_pcm_chunk_invalid_sample_count() {
        let fmt = PcmFormat::new(44100, 2);
        let samples = vec![0.0_f32; 1000]; // Not 1024 * 2
        let chunk = PcmChunk::new(fmt, samples, 1024, 0);
        assert!(chunk.is_none());
    }

    #[test]
    fn test_pcm_chunk_overflow_protection() {
        let fmt = PcmFormat::new(44100, 2);
        let samples = vec![0.0_f32; 10];
        let chunk = PcmChunk::new(fmt, samples, usize::MAX, 0);
        assert!(chunk.is_none()); // checked_mul overflows
    }

    #[test]
    fn test_pcm_chunk_duration() {
        let fmt = PcmFormat::new(44100, 2);
        let samples = vec![0.0_f32; 88200]; // 44100 frames * 2 ch = 1 second
        let chunk = PcmChunk::new(fmt, samples, 44100, 0).unwrap();
        assert!((chunk.duration_seconds() - 1.0).abs() < f64::EPSILON);
    }

    #[test]
    fn test_pcm_chunk_finite_check() {
        let fmt = PcmFormat::new(44100, 1);
        let samples = vec![0.5_f32, f32::NAN, -0.5];
        let chunk = PcmChunk::new(fmt, samples, 3, 0).unwrap();
        assert!(!chunk.samples_are_finite());
    }
}
