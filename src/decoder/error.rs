//! # SONAR — Decoder Error Types
//!
//! Application-owned error representation for all audio decoding failures.
//! Third-party decoder error types are converted into these variants at the
//! subsystem boundary and must not leak into unrelated modules.

use std::fmt;

/// Errors produced by the audio decoding subsystem.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DecoderError {
    /// The specified file path does not exist.
    FileNotFound(String),
    /// Insufficient permissions to read the file.
    PermissionDenied(String),
    /// A general I/O error occurred during file reading.
    IoError(String),
    /// The file exists but contains zero bytes.
    EmptyFile(String),
    /// The file container format is not recognized or not supported.
    UnsupportedContainer(String),
    /// The audio codec within the container is not supported.
    UnsupportedCodec(String),
    /// The file contains no decodable audio track.
    NoAudioTrack,
    /// Stream parameters (sample rate, channels, etc.) are invalid.
    InvalidStreamParameters(String),
    /// A packet could not be decoded due to data corruption.
    /// May be recoverable (next packet) or fatal depending on context.
    CorruptedPacket(String),
    /// The input stream ended before the container indicated completion.
    TruncatedInput(String),
    /// The decoder could not be initialized for the selected track.
    DecoderInitFailed(String),
    /// Sample format conversion to the application PCM representation failed.
    SampleConversionFailed(String),
    /// The stream ended at an unexpected position (distinct from normal EOF).
    UnexpectedEof,
    /// The decoder state is invalid and requires re-initialization.
    ResetRequired,
}

impl fmt::Display for DecoderError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::FileNotFound(path) => write!(f, "File not found: {path}"),
            Self::PermissionDenied(path) => write!(f, "Permission denied: {path}"),
            Self::IoError(msg) => write!(f, "I/O error: {msg}"),
            Self::EmptyFile(path) => write!(f, "Empty file: {path}"),
            Self::UnsupportedContainer(fmt_name) => {
                write!(f, "Unsupported container format: {fmt_name}")
            }
            Self::UnsupportedCodec(codec) => write!(f, "Unsupported audio codec: {codec}"),
            Self::NoAudioTrack => write!(f, "No decodable audio track found"),
            Self::InvalidStreamParameters(msg) => {
                write!(f, "Invalid stream parameters: {msg}")
            }
            Self::CorruptedPacket(msg) => write!(f, "Corrupted audio packet: {msg}"),
            Self::TruncatedInput(msg) => write!(f, "Truncated input: {msg}"),
            Self::DecoderInitFailed(msg) => write!(f, "Decoder initialization failed: {msg}"),
            Self::SampleConversionFailed(msg) => {
                write!(f, "Sample conversion failed: {msg}")
            }
            Self::UnexpectedEof => write!(f, "Unexpected end of stream"),
            Self::ResetRequired => write!(f, "Decoder reset required"),
        }
    }
}

impl std::error::Error for DecoderError {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_error_display_messages() {
        let err = DecoderError::FileNotFound("test.wav".into());
        assert_eq!(err.to_string(), "File not found: test.wav");

        let err = DecoderError::NoAudioTrack;
        assert_eq!(err.to_string(), "No decodable audio track found");

        let err = DecoderError::UnexpectedEof;
        assert_eq!(err.to_string(), "Unexpected end of stream");
    }

    #[test]
    fn test_error_is_std_error() {
        let err: Box<dyn std::error::Error> =
            Box::new(DecoderError::UnsupportedCodec("AAC".into()));
        assert!(err.to_string().contains("AAC"));
    }
}
