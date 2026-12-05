//! # SONAR — Cross-Language Data Transfer Objects (DTOs)
//!
//! Strongly-typed, owned value types crossing the Flutter Rust Bridge boundary.
//! Designed in strict conformance with `docs/architecture/DTO-SPECIFICATION.md`.

use crate::decoder::AudioFileMetadata;
use crate::playback::PlaybackSnapshot;
use std::time::{SystemTime, UNIX_EPOCH};

/// Serialized track information safe for cross-language FFI transfer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrackDto {
    /// Unique track identifier (derived from canonical file path).
    pub id: String,
    /// Track title, or file name if tags are absent.
    pub title: String,
    /// Artist name, or "Unknown Artist".
    pub artist: String,
    /// Album title, if present in metadata.
    pub album: Option<String>,
    /// Track duration in milliseconds.
    pub duration_ms: u64,
    /// Uniform resource identifier or local path.
    pub uri: String,
    /// Originating provider identifier ("local" for local disk playback).
    pub provider_id: String,
}

impl TrackDto {
    /// Constructs a [TrackDto] from a domain [Track](crate::domain::Track).
    #[must_use]
    pub fn from_domain_track(
        track: &crate::domain::Track,
        artist_name: Option<&str>,
        album_title: Option<&str>,
    ) -> Self {
        Self {
            id: track.id.to_string(),
            title: track.title.clone(),
            artist: artist_name.unwrap_or("Unknown Artist").to_string(),
            album: album_title.map(String::from),
            duration_ms: track.duration.map(|d| d.as_millis() as u64).unwrap_or(0),
            uri: track.source.uri().to_string(),
            provider_id: match &track.source {
                crate::domain::TrackSource::LocalFile { .. } => "local".to_string(),
                crate::domain::TrackSource::Provider { provider_id, .. } => provider_id.clone(),
            },
        }
    }
    /// Constructs a [`TrackDto`] from engine [`AudioFileMetadata`].
    #[must_use]
    pub fn from_metadata(meta: &AudioFileMetadata) -> Self {
        let path = std::path::Path::new(&meta.file_path);
        let fallback_title = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("Unknown Track")
            .to_string();

        let title = meta.tags.title.clone().unwrap_or(fallback_title);
        let artist = meta
            .tags
            .artist
            .clone()
            .unwrap_or_else(|| "Unknown Artist".to_string());
        let album = meta.tags.album.clone();
        let duration_ms = meta
            .duration_seconds
            .map(|s| (s * 1000.0).max(0.0) as u64)
            .unwrap_or(0);

        Self {
            id: meta.file_path.clone(),
            title,
            artist,
            album,
            duration_ms,
            uri: meta.file_path.clone(),
            provider_id: "local".to_string(),
        }
    }
}

/// Point-in-time snapshot of engine playback metrics for the UI.
#[derive(Debug, Clone, PartialEq)]
pub struct PlaybackSnapshotDto {
    /// State machine identifier string ("Empty", "Loading", "Ready", "Playing", "Paused", "Stopped", "Completed", "Error").
    pub state: String,
    /// Active track information, if one is currently loaded.
    pub current_track: Option<TrackDto>,
    /// Elapsed playback duration in milliseconds.
    pub elapsed_ms: u64,
    /// Estimated total duration in milliseconds, if available.
    pub total_duration_ms: Option<u64>,
    /// Volume level (`0.0..=1.0`).
    pub volume: f32,
    /// Whether audio output is currently muted.
    pub is_muted: bool,
    /// Human-readable active output device name.
    pub device_name: String,
    /// Cumulative underrun count.
    pub underrun_count: u64,
}

impl PlaybackSnapshotDto {
    /// Converts internal [`PlaybackSnapshot`] into cross-language [`PlaybackSnapshotDto`].
    #[must_use]
    pub fn from_snapshot(snap: &PlaybackSnapshot) -> Self {
        Self {
            state: snap.state.to_string(),
            current_track: snap.metadata.as_ref().map(TrackDto::from_metadata),
            elapsed_ms: snap.elapsed.as_millis() as u64,
            total_duration_ms: snap.total_duration.map(|d| d.as_millis() as u64),
            volume: snap.volume,
            is_muted: snap.is_muted,
            device_name: snap.device_name.clone(),
            underrun_count: snap.underruns,
        }
    }

    /// Constructs an empty initial snapshot.
    #[must_use]
    pub fn empty() -> Self {
        Self::from_snapshot(&PlaybackSnapshot::empty())
    }
}

/// Bounded frequency spectrum frame for real-time visualization.
///
/// Contains the authentic 24 logarithmic frequency magnitude bins (`0.0..=1.0`)
/// calculated by the engine's [`SpectrumAnalyzer`]. Zero raw PCM audio crosses this boundary.
#[derive(Debug, Clone, PartialEq)]
pub struct VisualizerFrameDto {
    /// Magnitudes for each frequency bar (length = 24, normalized `0.0..=1.0`).
    pub magnitudes: Vec<f32>,
    /// Monotonic timestamp in milliseconds when this frame was captured.
    pub timestamp_ms: u64,
}

impl VisualizerFrameDto {
    /// Constructs a new [`VisualizerFrameDto`] from an array of 24 magnitude bars.
    #[must_use]
    pub fn from_bars(bars: &[f32; crate::visualization::SPECTRUM_BARS]) -> Self {
        let timestamp_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_millis() as u64)
            .unwrap_or(0);

        Self {
            magnitudes: bars.to_vec(),
            timestamp_ms,
        }
    }

    /// Returns a silent / zero-initialized visualizer frame.
    #[must_use]
    pub fn silent() -> Self {
        Self {
            magnitudes: vec![0.0; crate::visualization::SPECTRUM_BARS],
            timestamp_ms: 0,
        }
    }
}

/// Structured playback error representation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlaybackErrorDto {
    /// Error code categorizing the failure ("FILE_NOT_FOUND", "DECODER_ERROR", etc.).
    pub code: String,
    /// Detailed human-readable error description.
    pub message: String,
    /// Whether the error is recoverable without restarting the application.
    pub recoverable: bool,
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::decoder::{AudioFileMetadata, AudioTags, CodecType, ContainerType, TrackInfo};

    #[test]
    fn test_track_dto_from_metadata() {
        let meta = AudioFileMetadata {
            file_path: "C:/music/test.wav".to_string(),
            container: ContainerType::Wav,
            track: TrackInfo {
                track_index: 0,
                codec: CodecType::Pcm,
                sample_rate: 44100,
                channels: 2,
                bit_depth: Some(16),
                channel_layout: Some("Stereo".to_string()),
            },
            tags: AudioTags {
                title: Some("My Song".to_string()),
                artist: Some("Artist Name".to_string()),
                album: Some("Album Name".to_string()),
            },
            duration_seconds: Some(120.5),
            total_frames: Some(5314050),
        };

        let dto = TrackDto::from_metadata(&meta);
        assert_eq!(dto.title, "My Song");
        assert_eq!(dto.artist, "Artist Name");
        assert_eq!(dto.album.as_deref(), Some("Album Name"));
        assert_eq!(dto.duration_ms, 120500);
        assert_eq!(dto.uri, "C:/music/test.wav");
        assert_eq!(dto.provider_id, "local");
    }

    #[test]
    fn test_track_dto_fallback_when_tags_empty() {
        let meta = AudioFileMetadata {
            file_path: "C:/music/track01.mp3".to_string(),
            container: ContainerType::Mp3,
            track: TrackInfo {
                track_index: 0,
                codec: CodecType::Mp3,
                sample_rate: 48000,
                channels: 2,
                bit_depth: None,
                channel_layout: None,
            },
            tags: AudioTags::default(),
            duration_seconds: None,
            total_frames: None,
        };

        let dto = TrackDto::from_metadata(&meta);
        assert_eq!(dto.title, "track01");
        assert_eq!(dto.artist, "Unknown Artist");
        assert_eq!(dto.duration_ms, 0);
    }

    #[test]
    fn test_visualizer_frame_dto_is_bounded_to_24_bars() {
        let bars = [0.5_f32; crate::visualization::SPECTRUM_BARS];
        let frame = VisualizerFrameDto::from_bars(&bars);
        assert_eq!(frame.magnitudes.len(), 24);
        assert_eq!(frame.magnitudes[0], 0.5);

        let silent = VisualizerFrameDto::silent();
        assert_eq!(silent.magnitudes.len(), 24);
        assert_eq!(silent.magnitudes.iter().sum::<f32>(), 0.0);
    }

    #[test]
    fn test_playback_snapshot_dto_empty() {
        let snap = PlaybackSnapshotDto::empty();
        assert_eq!(snap.state, "Empty");
        assert!(snap.current_track.is_none());
        assert_eq!(snap.elapsed_ms, 0);
        assert_eq!(snap.volume, 1.0);
        assert!(!snap.is_muted);
    }
}
