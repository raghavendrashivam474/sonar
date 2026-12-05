//! # SONAR — Track Domain Model
//!
//! Fundamental domain representation of an individual playable music item.
//! Completely independent of audio hardware and decoding backends.

use crate::decoder::AudioFileMetadata;
use crate::domain::album::Album;
use crate::domain::errors::ValidationError;
use crate::domain::identifiers::{AlbumId, ArtistId, TrackId};
use crate::library::metadata::ExtractedFileMetadata;
use std::path::Path;
use std::time::Duration;

/// Safely converts a floating-point seconds value to [`Duration`].
///
/// Returns `None` if `secs` is NaN, infinite, negative, or exceeds
/// the maximum representable duration (`u64::MAX` seconds).
#[must_use]
pub fn safe_duration_from_secs_f64(secs: f64) -> Option<Duration> {
    if !secs.is_finite() || secs < 0.0 {
        return None;
    }
    Duration::try_from_secs_f64(secs).ok()
}

/// Origin and retrieval method of a playable track.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TrackSource {
    /// Local filesystem path (string representation for technology-agnostic storage).
    LocalFile { path: String },
    /// Future provider-backed resource (e.g. streaming URI or cloud cache).
    Provider { provider_id: String, uri: String },
}

impl TrackSource {
    /// Constructs a local file source.
    pub fn local(path: impl Into<String>) -> Result<Self, ValidationError> {
        let path = path.into();
        let trimmed = path.trim();
        if trimmed.is_empty() {
            if path.is_empty() {
                return Err(ValidationError::EmptyField {
                    field: "track_source.path",
                });
            }
            return Err(ValidationError::WhitespaceOnly {
                field: "track_source.path",
            });
        }
        Ok(Self::LocalFile { path })
    }

    /// Constructs a provider-backed track source.
    pub fn provider(
        provider_id: impl Into<String>,
        uri: impl Into<String>,
    ) -> Result<Self, ValidationError> {
        let provider_id = provider_id.into();
        let uri = uri.into();
        if provider_id.trim().is_empty() {
            return Err(ValidationError::EmptyField {
                field: "track_source.provider_id",
            });
        }
        if uri.trim().is_empty() {
            return Err(ValidationError::EmptyField {
                field: "track_source.uri",
            });
        }
        Ok(Self::Provider { provider_id, uri })
    }

    /// Returns a reference string representing the resource location.
    #[must_use]
    pub fn uri(&self) -> &str {
        match self {
            Self::LocalFile { path } => path,
            Self::Provider { uri, .. } => uri,
        }
    }
}

/// An individual music track entity in the domain model.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Track {
    /// Stable domain identity.
    pub id: TrackId,
    /// Track title.
    pub title: String,
    /// Credited artist associations.
    pub artists: Vec<ArtistId>,
    /// Associated album, if any.
    pub album: Option<AlbumId>,
    /// Track duration, if known.
    pub duration: Option<Duration>,
    /// Position within album / disc, if known.
    pub track_number: Option<u32>,
    /// Disc number within multi-disc release.
    pub disc_number: Option<u32>,
    /// Audio source descriptor.
    pub source: TrackSource,
}

impl Track {
    /// Constructs and validates a new [`Track`].
    ///
    /// # Errors
    /// Returns [`ValidationError`] if `title` is empty or whitespace-only.
    pub fn new(
        id: TrackId,
        title: impl Into<String>,
        source: TrackSource,
    ) -> Result<Self, ValidationError> {
        let title = title.into();
        let trimmed = title.trim();
        if trimmed.is_empty() {
            if title.is_empty() {
                return Err(ValidationError::EmptyField {
                    field: "track.title",
                });
            }
            return Err(ValidationError::WhitespaceOnly {
                field: "track.title",
            });
        }
        Ok(Self {
            id,
            title,
            artists: Vec::new(),
            album: None,
            duration: None,
            track_number: None,
            disc_number: None,
            source,
        })
    }

    /// Builder method to attach an artist identifier.
    #[must_use]
    pub fn with_artist(mut self, artist_id: ArtistId) -> Self {
        if !self.artists.contains(&artist_id) {
            self.artists.push(artist_id);
        }
        self
    }

    /// Builder method to associate an album identifier.
    #[must_use]
    pub fn with_album(mut self, album_id: AlbumId) -> Self {
        self.album = Some(album_id);
        self
    }

    /// Builder method to set duration.
    #[must_use]
    pub fn with_duration(mut self, duration: Duration) -> Self {
        self.duration = Some(duration);
        self
    }

    /// Builder method to set track number.
    #[must_use]
    pub fn with_track_number(mut self, track_number: u32) -> Self {
        self.track_number = Some(track_number);
        self
    }

    /// Builder method to set disc number.
    #[must_use]
    pub fn with_disc_number(mut self, disc_number: u32) -> Self {
        self.disc_number = Some(disc_number);
        self
    }

    /// Non-intrusive domain factory from probed audio file metadata.
    ///
    /// Uses canonical file path as the track identity and source.
    pub fn from_metadata(meta: &AudioFileMetadata) -> Result<Self, ValidationError> {
        let path_obj = Path::new(&meta.file_path);
        let fallback_title = path_obj
            .file_stem()
            .and_then(|s| s.to_str())
            .filter(|s| !s.trim().is_empty())
            .unwrap_or("Unknown Track");
        let title = meta
            .tags
            .title
            .as_deref()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or(fallback_title);

        let track_id = TrackId::new(&meta.file_path)?;
        let source = TrackSource::local(&meta.file_path)?;
        let mut track = Self::new(track_id, title, source)?;

        if let Some(artist_name) = &meta.tags.artist {
            if let Ok(artist_id) = ArtistId::new(artist_name) {
                track = track.with_artist(artist_id);
            }
        }

        if let Some(album_name) = &meta.tags.album {
            if let Ok(album_id) = AlbumId::new(album_name) {
                track = track.with_album(album_id);
            }
        }

        if let Some(secs) = meta.duration_seconds {
            if let Some(dur) = safe_duration_from_secs_f64(secs) {
                track = track.with_duration(dur);
            }
        }

        if let Some(tn) = meta.tags.track_number {
            track = track.with_track_number(tn);
        }

        if let Some(dn) = meta.tags.disc_number {
            track = track.with_disc_number(dn);
        }

        Ok(track)
    }

    /// Constructs a [`Track`] from library [`ExtractedFileMetadata`].
    ///
    /// Preserves strict separation between location-based identity and OS playback access:
    /// - **Identity (`Track.id`):** Derived from `extracted.discovered.normalized_path`.
    /// - **Playback access (`Track.source`):** Derived from `extracted.discovered.original_path`.
    ///
    /// Enforces:
    /// - Filename stem fallback if the title tag is absent or blank.
    /// - Non-overwriting track artist semantics (album artist is not added as track artist).
    /// - Deterministic composite album identity aligned with [`Album::derive_id`].
    /// - Safe, non-panicking duration conversion.
    /// - Direct mapping of track and disc numbers.
    pub fn from_extracted(extracted: &ExtractedFileMetadata) -> Result<Self, ValidationError> {
        let fallback_title = extracted
            .discovered
            .original_path
            .file_stem()
            .and_then(|s| s.to_str())
            .filter(|s| !s.trim().is_empty())
            .unwrap_or("Unknown Track");

        let tags = extracted.tags();
        let title = tags
            .title
            .as_deref()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or(fallback_title);

        let track_id = TrackId::new(&extracted.discovered.normalized_path)?;
        let source = TrackSource::local(extracted.discovered.original_path.to_string_lossy())?;

        let mut track = Self::new(track_id, title, source)?;

        // Track artist association (Track artist only; Album artist is NOT mixed in)
        if let Some(artist_name) = tags
            .artist
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            if let Ok(artist_id) = ArtistId::new(artist_name) {
                track = track.with_artist(artist_id);
            }
        }

        // Album association using collision-resistant AlbumId aligned with Album::from_extracted
        if let Some(album_title) = tags
            .album
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            let effective_artist = tags
                .album_artist
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .or_else(|| {
                    tags.artist
                        .as_deref()
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                });

            if let Ok(album_id) = Album::derive_id(album_title, effective_artist) {
                track = track.with_album(album_id);
            }
        }

        // Duration conversion with safety guards
        if let Some(secs) = extracted.duration_seconds() {
            if let Some(dur) = safe_duration_from_secs_f64(secs) {
                track = track.with_duration(dur);
            }
        }

        if let Some(tn) = tags.track_number {
            track = track.with_track_number(tn);
        }

        if let Some(dn) = tags.disc_number {
            track = track.with_disc_number(dn);
        }

        Ok(track)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::decoder::{AudioTags, CodecType, ContainerType, TrackInfo};
    use crate::library::discovery::{DiscoveredAudioFile, SupportedAudioFormat};
    use std::path::PathBuf;

    #[test]
    fn valid_track_constructs() {
        let id = TrackId::new("trk-100").unwrap();
        let art_id = ArtistId::new("art-01").unwrap();
        let alb_id = AlbumId::new("alb-01").unwrap();
        let src = TrackSource::local("C:/music/track.wav").unwrap();

        let track = Track::new(id.clone(), "Aerodynamic", src.clone())
            .unwrap()
            .with_artist(art_id.clone())
            .with_album(alb_id.clone())
            .with_duration(Duration::from_secs(212))
            .with_track_number(2)
            .with_disc_number(1);

        assert_eq!(track.id, id);
        assert_eq!(track.title, "Aerodynamic");
        assert_eq!(track.source, src);
        assert_eq!(track.artists, vec![art_id]);
        assert_eq!(track.album, Some(alb_id));
        assert_eq!(track.duration, Some(Duration::from_secs(212)));
        assert_eq!(track.track_number, Some(2));
        assert_eq!(track.disc_number, Some(1));
    }

    #[test]
    fn track_empty_title_rejected() {
        let id = TrackId::new("trk-100").unwrap();
        let src = TrackSource::local("track.wav").unwrap();
        let err = Track::new(id, "", src).unwrap_err();
        assert_eq!(
            err,
            ValidationError::EmptyField {
                field: "track.title"
            }
        );
    }

    #[test]
    fn track_from_metadata_conversion() {
        let meta = AudioFileMetadata {
            file_path: "C:/music/sample.flac".to_string(),
            container: ContainerType::Flac,
            track: TrackInfo {
                track_index: 0,
                codec: CodecType::Flac,
                sample_rate: 44100,
                channels: 2,
                bit_depth: Some(16),
                channel_layout: Some("Stereo".to_string()),
            },
            tags: AudioTags {
                title: Some("Harder, Better, Faster, Stronger".to_string()),
                artist: Some("Daft Punk".to_string()),
                album: Some("Discovery".to_string()),
                track_number: Some(4),
                disc_number: Some(1),
                ..Default::default()
            },
            duration_seconds: Some(224.5),
            total_frames: Some(9900450),
        };

        let track = Track::from_metadata(&meta).expect("metadata conversion succeeds");
        assert_eq!(track.id.as_str(), "C:/music/sample.flac");
        assert_eq!(track.title, "Harder, Better, Faster, Stronger");
        assert_eq!(track.artists[0].as_str(), "Daft Punk");
        assert_eq!(track.album.as_ref().unwrap().as_str(), "Discovery");
        assert_eq!(track.duration, Some(Duration::from_secs_f64(224.5)));
        assert_eq!(track.track_number, Some(4));
        assert_eq!(track.disc_number, Some(1));
    }

    #[test]
    fn track_from_extracted_separates_identity_and_source() {
        let discovered = DiscoveredAudioFile {
            original_path: PathBuf::from(r"C:\Music\Special Tracks\song.flac"),
            normalized_path: "C:/Music/Special Tracks/song.flac".to_string(),
            format: SupportedAudioFormat::Flac,
            file_size_bytes: 5000,
        };
        let audio = AudioFileMetadata {
            file_path: r"C:\Music\Special Tracks\song.flac".to_string(),
            container: ContainerType::Flac,
            track: TrackInfo {
                track_index: 0,
                codec: CodecType::Flac,
                sample_rate: 44100,
                channels: 2,
                bit_depth: Some(16),
                channel_layout: Some("Stereo".to_string()),
            },
            tags: AudioTags {
                title: Some("One More Time".to_string()),
                artist: Some("Daft Punk".to_string()),
                album_artist: Some("Various Artists".to_string()), // Should NOT overwrite track artist!
                album: Some("Discovery".to_string()),
                track_number: Some(1),
                disc_number: Some(1),
                ..Default::default()
            },
            duration_seconds: Some(320.0),
            total_frames: Some(14112000),
        };
        let extracted = ExtractedFileMetadata::new(discovered, audio);

        let track = Track::from_extracted(&extracted).expect("conversion succeeds");

        // Identity MUST use normalized path
        assert_eq!(track.id.as_str(), "C:/Music/Special Tracks/song.flac");
        // Playback source MUST use original path
        assert_eq!(
            track.source,
            TrackSource::LocalFile {
                path: r"C:\Music\Special Tracks\song.flac".to_string()
            }
        );
        assert_eq!(track.title, "One More Time");
        // Only track artist is recorded; album_artist did not overwrite it
        assert_eq!(track.artists.len(), 1);
        assert_eq!(track.artists[0].as_str(), "Daft Punk");
        // Album ID incorporates album_artist ("A:15:Various Artists9:Discovery")
        assert_eq!(
            track.album.as_ref().unwrap().as_str(),
            "A:15:Various Artists9:Discovery"
        );
        assert_eq!(track.duration, Some(Duration::from_secs(320)));
        assert_eq!(track.track_number, Some(1));
        assert_eq!(track.disc_number, Some(1));
    }

    #[test]
    fn track_from_extracted_falls_back_to_file_stem_when_title_missing() {
        let discovered = DiscoveredAudioFile {
            original_path: PathBuf::from("/music/01-untitled_track.mp3"),
            normalized_path: "/music/01-untitled_track.mp3".to_string(),
            format: SupportedAudioFormat::Mp3,
            file_size_bytes: 3000,
        };
        let audio = AudioFileMetadata {
            file_path: "/music/01-untitled_track.mp3".to_string(),
            container: ContainerType::Mp3,
            track: TrackInfo {
                track_index: 0,
                codec: CodecType::Mp3,
                sample_rate: 44100,
                channels: 2,
                bit_depth: None,
                channel_layout: Some("Stereo".to_string()),
            },
            tags: AudioTags {
                title: Some("   \t ".to_string()), // blank title should fall back
                artist: None,
                album: None,
                ..Default::default()
            },
            duration_seconds: None,
            total_frames: None,
        };
        let extracted = ExtractedFileMetadata::new(discovered, audio);

        let track = Track::from_extracted(&extracted).expect("fallback title succeeds");
        assert_eq!(track.title, "01-untitled_track");
        assert!(track.artists.is_empty());
        assert_eq!(track.album, None);
        assert_eq!(track.duration, None);
    }

    #[test]
    fn safe_duration_conversion_handles_all_edge_cases() {
        assert_eq!(safe_duration_from_secs_f64(0.0), Some(Duration::ZERO));
        assert_eq!(
            safe_duration_from_secs_f64(12.345),
            Some(Duration::from_secs_f64(12.345))
        );
        assert_eq!(safe_duration_from_secs_f64(-0.001), None);
        assert_eq!(safe_duration_from_secs_f64(-100.0), None);
        assert_eq!(safe_duration_from_secs_f64(f64::NAN), None);
        assert_eq!(safe_duration_from_secs_f64(f64::INFINITY), None);
        assert_eq!(safe_duration_from_secs_f64(f64::NEG_INFINITY), None);
        assert_eq!(safe_duration_from_secs_f64(1e30), None);
    }
}
