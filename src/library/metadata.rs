//! # SONAR — Library Metadata Extraction Subsystem
//!
//! Bridges local filesystem discovery and container probing to construct
//! enriched in-memory metadata records without decoding audio packets to PCM.
//!
//! Strictly isolated from real-time audio playback execution.

use crate::decoder::{
    inspect_file, AudioFileMetadata, AudioTags, CodecType, ContainerType, DecoderError,
};
use crate::library::discovery::{DiscoveredAudioFile, SupportedAudioFormat};
use std::fmt;
use std::path::Path;

/// Structured errors encountered during file metadata extraction.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MetadataExtractionError {
    /// Audio decoder / container demuxer error with path context.
    DecoderFailure { path: String, error: DecoderError },
    /// Filesystem error accessing file metadata during extraction.
    FilesystemError { path: String, reason: String },
    /// File size is zero bytes.
    EmptyFile { path: String },
}

impl fmt::Display for MetadataExtractionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::DecoderFailure { path, error } => {
                write!(f, "Metadata extraction failed for '{path}': {error}")
            }
            Self::FilesystemError { path, reason } => {
                write!(f, "Filesystem error for '{path}': {reason}")
            }
            Self::EmptyFile { path } => {
                write!(f, "Empty audio file (0 bytes): '{path}'")
            }
        }
    }
}

impl std::error::Error for MetadataExtractionError {}

/// Unified metadata record owned by the library subsystem.
///
/// Composes filesystem discovery information ([`DiscoveredAudioFile`])
/// with audio container and stream properties ([`AudioFileMetadata`])
/// without duplicating internal fields.
#[derive(Debug, Clone, PartialEq)]
pub struct ExtractedFileMetadata {
    /// Discovered filesystem entry.
    pub discovered: DiscoveredAudioFile,
    /// Decoder-inspected audio stream parameters and tags.
    pub audio: AudioFileMetadata,
}

impl ExtractedFileMetadata {
    /// Constructs a new [`ExtractedFileMetadata`] composite record.
    #[must_use]
    pub fn new(discovered: DiscoveredAudioFile, audio: AudioFileMetadata) -> Self {
        Self { discovered, audio }
    }

    /// Returns the normalized path identity of the track.
    #[must_use]
    pub fn normalized_path(&self) -> &str {
        &self.discovered.normalized_path
    }

    /// Returns the original filesystem path for OS file opening.
    #[must_use]
    pub fn original_path(&self) -> &Path {
        &self.discovered.original_path
    }

    /// Returns the detected supported audio format.
    #[must_use]
    pub fn format(&self) -> SupportedAudioFormat {
        self.discovered.format
    }

    /// Returns the file size in bytes.
    #[must_use]
    pub fn file_size_bytes(&self) -> u64 {
        self.discovered.file_size_bytes
    }

    /// Returns the container format.
    #[must_use]
    pub fn container(&self) -> &ContainerType {
        &self.audio.container
    }

    /// Returns the audio codec.
    #[must_use]
    pub fn codec(&self) -> &CodecType {
        &self.audio.track.codec
    }

    /// Returns the stream sample rate in Hz (guaranteed > 0 by decoder probe).
    #[must_use]
    pub fn sample_rate(&self) -> u32 {
        self.audio.track.sample_rate
    }

    /// Returns the stream channel count (guaranteed > 0 by decoder probe).
    #[must_use]
    pub fn channels(&self) -> u16 {
        self.audio.track.channels
    }

    /// Returns the bit depth, if meaningful and available for this codec.
    #[must_use]
    pub fn bit_depth(&self) -> Option<u32> {
        self.audio.track.bit_depth
    }

    /// Returns the channel layout description if available (e.g. "Stereo", "Mono").
    #[must_use]
    pub fn channel_layout(&self) -> Option<&str> {
        self.audio.track.channel_layout.as_deref()
    }

    /// Returns estimated duration in seconds, if reliably available.
    #[must_use]
    pub fn duration_seconds(&self) -> Option<f64> {
        self.audio.duration_seconds
    }

    /// Returns total audio frame count, if reliably available.
    #[must_use]
    pub fn total_frames(&self) -> Option<u64> {
        self.audio.total_frames
    }

    /// Returns a reference to the descriptive metadata tags.
    #[must_use]
    pub fn tags(&self) -> &AudioTags {
        &self.audio.tags
    }
}

/// Extracts metadata from a discovered audio file by probing container headers.
///
/// Guaranteed **zero PCM decoding**: only container headers and stream parameters
/// are demuxed.
///
/// # Errors
/// Returns a [`MetadataExtractionError`] if the file cannot be inspected or contains
/// invalid audio stream parameters.
pub fn extract_file_metadata(
    discovered: DiscoveredAudioFile,
) -> Result<ExtractedFileMetadata, MetadataExtractionError> {
    if discovered.file_size_bytes == 0 {
        return Err(MetadataExtractionError::EmptyFile {
            path: discovered.normalized_path.clone(),
        });
    }

    let audio = inspect_file(&discovered.original_path).map_err(|e| {
        MetadataExtractionError::DecoderFailure {
            path: discovered.normalized_path.clone(),
            error: e,
        }
    })?;

    Ok(ExtractedFileMetadata::new(discovered, audio))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn test_extracted_metadata_composition_and_accessors() {
        let discovered = DiscoveredAudioFile {
            original_path: PathBuf::from("tests/fixtures/sample.flac"),
            normalized_path: "tests/fixtures/sample.flac".to_string(),
            format: SupportedAudioFormat::Flac,
            file_size_bytes: 7468,
        };

        let meta =
            extract_file_metadata(discovered).expect("FLAC fixture metadata extraction succeeds");
        assert_eq!(meta.normalized_path(), "tests/fixtures/sample.flac");
        assert_eq!(meta.format(), SupportedAudioFormat::Flac);
        assert_eq!(meta.file_size_bytes(), 7468);
        assert_eq!(meta.container(), &ContainerType::Flac);
        assert_eq!(meta.codec(), &CodecType::Flac);
        assert_eq!(meta.sample_rate(), 44100);
        assert_eq!(meta.channels(), 2);
        assert_eq!(meta.channel_layout(), Some("Stereo"));
        assert_eq!(meta.total_frames(), Some(11025));
    }

    #[test]
    fn test_extract_empty_file_returns_structured_error() {
        let discovered = DiscoveredAudioFile {
            original_path: PathBuf::from("empty.wav"),
            normalized_path: "empty.wav".to_string(),
            format: SupportedAudioFormat::Wav,
            file_size_bytes: 0,
        };

        let err = extract_file_metadata(discovered).unwrap_err();
        assert_eq!(
            err,
            MetadataExtractionError::EmptyFile {
                path: "empty.wav".to_string()
            }
        );
    }

    #[test]
    fn test_extract_missing_file_returns_decoder_failure() {
        let discovered = DiscoveredAudioFile {
            original_path: PathBuf::from("nonexistent_test_track_9999.wav"),
            normalized_path: "nonexistent_test_track_9999.wav".to_string(),
            format: SupportedAudioFormat::Wav,
            file_size_bytes: 1024,
        };

        let err = extract_file_metadata(discovered).unwrap_err();
        match err {
            MetadataExtractionError::DecoderFailure { path, error } => {
                assert_eq!(path, "nonexistent_test_track_9999.wav");
                assert!(matches!(error, DecoderError::FileNotFound(_)));
            }
            other => panic!("Expected DecoderFailure, got {other:?}"),
        }
    }
}
