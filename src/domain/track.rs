//! # SONAR — Track Domain Model
//!
//! Fundamental domain representation of an individual playable music item.
//! Completely independent of audio hardware and decoding backends.

use crate::decoder::AudioFileMetadata;
use crate::domain::errors::ValidationError;
use crate::domain::identifiers::{AlbumId, ArtistId, TrackId};
use std::path::Path;
use std::time::Duration;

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

    /// Non-intrusive domain factory from probed audio file metadata.
    ///
    /// Uses canonical file path as the track identity and source.
    pub fn from_metadata(meta: &AudioFileMetadata) -> Result<Self, ValidationError> {
        let path_obj = Path::new(&meta.file_path);
        let fallback_title = path_obj
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("Unknown Track");

        let title = meta.tags.title.as_deref().unwrap_or(fallback_title);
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
            if secs >= 0.0 {
                track = track.with_duration(Duration::from_secs_f64(secs));
            }
        }

        Ok(track)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::decoder::{AudioTags, CodecType, ContainerType, TrackInfo};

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
            .with_track_number(2);

        assert_eq!(track.id, id);
        assert_eq!(track.title, "Aerodynamic");
        assert_eq!(track.source, src);
        assert_eq!(track.artists, vec![art_id]);
        assert_eq!(track.album, Some(alb_id));
        assert_eq!(track.duration, Some(Duration::from_secs(212)));
        assert_eq!(track.track_number, Some(2));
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
    }
}
