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
    /// Unique track identifier (derived from canonical file path or domain ID).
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
    /// Constructs a [`TrackDto`] from a domain [`Track`](crate::domain::Track).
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

/// A single queue entry transfer object crossing the bridge boundary.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QueueEntryDto {
    /// Unique entry identifier (UUIDv4 string).
    pub id: String,
    /// Associated track identifier.
    pub track_id: String,
    /// Track title.
    pub title: String,
    /// Track artist.
    pub artist: String,
    /// Track album title, if present.
    pub album: Option<String>,
    /// Track duration in milliseconds.
    pub duration_ms: u64,
    /// Original file URI.
    pub uri: String,
    /// 0-based position within queue order.
    pub position: usize,
    /// Whether this entry is currently the active entry.
    pub is_current: bool,
}

/// Instantaneous, immutable snapshot of the entire playback queue.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QueueSnapshotDto {
    /// Ordered list of queue entries in current playback order.
    pub entries: Vec<QueueEntryDto>,
    /// Unique ID of the currently selected entry, if any.
    pub current_entry_id: Option<String>,
    /// 0-based index of the currently selected entry, if any.
    pub current_index: Option<usize>,
    /// Whether forward advancement is possible without wrapping.
    pub can_advance: bool,
    /// Whether backward retreat is possible without wrapping.
    pub can_retreat: bool,
    /// Total number of tracks in queue.
    pub total_tracks: usize,
}

impl QueueSnapshotDto {
    /// Constructs an empty queue snapshot.
    #[must_use]
    pub fn empty() -> Self {
        Self {
            entries: Vec::new(),
            current_entry_id: None,
            current_index: None,
            can_advance: false,
            can_retreat: false,
            total_tracks: 0,
        }
    }
}

/// Bounded frequency spectrum frame for real-time visualization.
///
/// Contains the authentic 24 logarithmic frequency magnitude bins (`0.0..=1.0`)
/// calculated by the engine's [`SpectrumAnalyzer`](crate::visualization::SpectrumAnalyzer).
/// Zero raw PCM audio crosses this boundary.
#[derive(Debug, Clone, PartialEq)]
pub struct VisualizerFrameDto {
    /// Magnitudes for each frequency bar (length = 24, normalized `0.0..=1.0`).
    pub magnitudes: Vec<f32>,
    /// Monotonic timestamp in milliseconds when this frame was captured.
    pub timestamp_ms: u64,
}

impl VisualizerFrameDto {
    /// Constructs a [`VisualizerFrameDto`] from 24 raw bar magnitudes.
    #[must_use]
    pub fn from_bars(bars: &[f32; 24]) -> Self {
        let timestamp_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_millis() as u64)
            .unwrap_or(0);
        Self {
            magnitudes: bars.to_vec(),
            timestamp_ms,
        }
    }

    /// Constructs an empty visualizer frame with all zero magnitudes.
    #[must_use]
    pub fn empty() -> Self {
        Self {
            magnitudes: vec![0.0; 24],
            timestamp_ms: 0,
        }
    }
}

/// Detailed track representation for library browsing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LibraryTrackDto {
    /// Unique track identifier.
    pub id: String,
    /// Track display title.
    pub title: String,
    /// Comma-separated credited artist names, or "Unknown Artist".
    pub artist: String,
    /// Artist domain identifiers.
    pub artist_ids: Vec<String>,
    /// Associated album title, if any.
    pub album: Option<String>,
    /// Associated album identifier, if any.
    pub album_id: Option<String>,
    /// Duration in milliseconds.
    pub duration_ms: u64,
    /// Position within album or release, if known.
    pub track_number: Option<u32>,
    /// Disc number within multi-disc release, if known.
    pub disc_number: Option<u32>,
    /// File path or source URI.
    pub uri: String,
}

/// Detailed album representation for library browsing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LibraryAlbumDto {
    /// Unique album domain identifier.
    pub id: String,
    /// Album display title.
    pub title: String,
    /// Comma-separated credited artist names, or "Unknown Artist".
    pub artist: String,
    /// Artist domain identifiers.
    pub artist_ids: Vec<String>,
    /// Release year, if known.
    pub release_year: Option<u32>,
    /// Artwork URI or path, if available.
    pub artwork_uri: Option<String>,
    /// Total number of tracks in album.
    pub track_count: usize,
}

/// Detailed artist representation for library browsing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LibraryArtistDto {
    /// Unique artist domain identifier.
    pub id: String,
    /// Artist display name.
    pub name: String,
    /// Total albums credited to this artist.
    pub album_count: usize,
    /// Total tracks credited to this artist.
    pub track_count: usize,
}

/// Point-in-time summary of total entities in the library.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LibrarySnapshotDto {
    /// Total indexed tracks.
    pub total_tracks: usize,
    /// Total indexed albums.
    pub total_albums: usize,
    /// Total indexed artists.
    pub total_artists: usize,
}

/// Metrics summary from a directory scan and reconciliation operation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LibraryScanResultDto {
    /// Normalized root path scanned.
    pub scanned_root: String,
    /// Supported audio files discovered on disk.
    pub files_discovered: usize,
    /// Audio files whose metadata was successfully extracted.
    pub files_extracted: usize,
    /// Audio files that failed metadata extraction.
    pub extraction_failures: usize,
    /// New tracks added to library.
    pub tracks_added: usize,
    /// Existing tracks updated with fresh metadata.
    pub tracks_updated: usize,
    /// Tracks removed because their files no longer exist.
    pub tracks_removed: usize,
    /// Total tracks in library after reconciliation.
    pub total_tracks: usize,
    /// Total albums in library after reconciliation.
    pub total_albums: usize,
    /// Total artists in library after reconciliation.
    pub total_artists: usize,
    /// Total elapsed wall-clock time in milliseconds.
    pub duration_ms: u64,
}

impl From<crate::application::LibraryScanSummary> for LibraryScanResultDto {
    fn from(s: crate::application::LibraryScanSummary) -> Self {
        Self {
            scanned_root: s.scanned_root,
            files_discovered: s.files_discovered,
            files_extracted: s.files_extracted,
            extraction_failures: s.extraction_failures,
            tracks_added: s.tracks_added,
            tracks_updated: s.tracks_updated,
            tracks_removed: s.tracks_removed,
            total_tracks: s.total_tracks,
            total_albums: s.total_albums,
            total_artists: s.total_artists,
            duration_ms: s.duration_ms,
        }
    }
}
