//! # SONAR — Audio Stream Configuration Models
//!
//! Application-owned data structures for inspecting supported sample rates,
//! channel counts, sample formats, and buffer sizes.

use cpal::{SampleFormat, SupportedBufferSize, SupportedStreamConfig, SupportedStreamConfigRange};
use std::fmt;

/// Application-owned representation of audio sample formats.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SampleFormatInfo {
    I8,
    I16,
    I24,
    I32,
    I64,
    U8,
    U16,
    U32,
    U64,
    F32,
    F64,
    Unknown,
}

impl From<SampleFormat> for SampleFormatInfo {
    fn from(format: SampleFormat) -> Self {
        match format {
            SampleFormat::I8 => Self::I8,
            SampleFormat::I16 => Self::I16,
            SampleFormat::I24 => Self::I24,
            SampleFormat::I32 => Self::I32,
            SampleFormat::I64 => Self::I64,
            SampleFormat::U8 => Self::U8,
            SampleFormat::U16 => Self::U16,
            SampleFormat::U32 => Self::U32,
            SampleFormat::U64 => Self::U64,
            SampleFormat::F32 => Self::F32,
            SampleFormat::F64 => Self::F64,
            _ => Self::Unknown,
        }
    }
}

impl fmt::Display for SampleFormatInfo {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::I8 => write!(f, "I8"),
            Self::I16 => write!(f, "I16"),
            Self::I24 => write!(f, "I24"),
            Self::I32 => write!(f, "I32"),
            Self::I64 => write!(f, "I64"),
            Self::U8 => write!(f, "U8"),
            Self::U16 => write!(f, "U16"),
            Self::U32 => write!(f, "U32"),
            Self::U64 => write!(f, "U64"),
            Self::F32 => write!(f, "F32"),
            Self::F64 => write!(f, "F64"),
            Self::Unknown => write!(f, "Unknown"),
        }
    }
}

/// Application-owned representation of stream buffer size constraints.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BufferSizeInfo {
    /// Backend provides an explicit minimum and maximum frame count range.
    Range { min: u32, max: u32 },
    /// Backend uses an internal/default buffer size negotiated at stream creation.
    BackendDefault,
}

impl From<&SupportedBufferSize> for BufferSizeInfo {
    fn from(buf: &SupportedBufferSize) -> Self {
        match buf {
            SupportedBufferSize::Range { min, max } => Self::Range {
                min: *min,
                max: *max,
            },
            SupportedBufferSize::Unknown => Self::BackendDefault,
        }
    }
}

impl fmt::Display for BufferSizeInfo {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Range { min, max } => write!(f, "{min}..={max} frames"),
            Self::BackendDefault => write!(f, "Backend-defined"),
        }
    }
}

/// Concrete stream configuration (e.g., the device's default operating config).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StreamConfigInfo {
    pub channels: u16,
    pub sample_rate: u32,
    pub sample_format: SampleFormatInfo,
    pub buffer_size: BufferSizeInfo,
}

impl From<SupportedStreamConfig> for StreamConfigInfo {
    fn from(config: SupportedStreamConfig) -> Self {
        Self {
            channels: config.channels(),
            sample_rate: config.sample_rate(),
            sample_format: SampleFormatInfo::from(config.sample_format()),
            buffer_size: BufferSizeInfo::from(config.buffer_size()),
        }
    }
}

/// A range of supported stream configurations reported by the audio hardware/backend.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StreamConfigRangeInfo {
    pub channels: u16,
    pub min_sample_rate: u32,
    pub max_sample_rate: u32,
    pub sample_format: SampleFormatInfo,
    pub buffer_size: BufferSizeInfo,
}

impl From<SupportedStreamConfigRange> for StreamConfigRangeInfo {
    fn from(range: SupportedStreamConfigRange) -> Self {
        Self {
            channels: range.channels(),
            min_sample_rate: range.min_sample_rate(),
            max_sample_rate: range.max_sample_rate(),
            sample_format: SampleFormatInfo::from(range.sample_format()),
            buffer_size: BufferSizeInfo::from(range.buffer_size()),
        }
    }
}

impl StreamConfigRangeInfo {
    /// Formats the sample rate range into a clean string (e.g. "44100 - 96000 Hz" or "48000 Hz").
    #[must_use]
    pub fn sample_rate_display(&self) -> String {
        if self.min_sample_rate == self.max_sample_rate {
            format!("{} Hz", self.min_sample_rate)
        } else {
            format!("{} - {} Hz", self.min_sample_rate, self.max_sample_rate)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_sample_format_conversions() {
        assert_eq!(
            SampleFormatInfo::from(SampleFormat::F32),
            SampleFormatInfo::F32
        );
        assert_eq!(
            SampleFormatInfo::from(SampleFormat::I16),
            SampleFormatInfo::I16
        );
        assert_eq!(SampleFormatInfo::F32.to_string(), "F32");
        assert_eq!(SampleFormatInfo::I16.to_string(), "I16");
    }

    #[test]
    fn test_buffer_size_display() {
        let range = BufferSizeInfo::Range { min: 64, max: 1024 };
        assert_eq!(range.to_string(), "64..=1024 frames");

        let default_buf = BufferSizeInfo::BackendDefault;
        assert_eq!(default_buf.to_string(), "Backend-defined");
    }

    #[test]
    fn test_stream_config_range_display() {
        let range = SupportedStreamConfigRange::new(
            2,
            44100,
            96000,
            SupportedBufferSize::Unknown,
            SampleFormat::F32,
        );
        let info = StreamConfigRangeInfo::from(range);
        assert_eq!(info.channels, 2);
        assert_eq!(info.min_sample_rate, 44100);
        assert_eq!(info.max_sample_rate, 96000);
        assert_eq!(info.sample_format, SampleFormatInfo::F32);
        assert_eq!(info.buffer_size, BufferSizeInfo::BackendDefault);
        assert_eq!(info.sample_rate_display(), "44100 - 96000 Hz");

        let fixed_range = SupportedStreamConfigRange::new(
            2,
            48000,
            48000,
            SupportedBufferSize::Unknown,
            SampleFormat::I16,
        );
        let fixed_info = StreamConfigRangeInfo::from(fixed_range);
        assert_eq!(fixed_info.sample_rate_display(), "48000 Hz");
    }
}
