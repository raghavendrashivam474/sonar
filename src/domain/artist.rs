//! # SONAR — Artist Domain Model
//!
//! Represents a music creator or credited performer.
//! Identity is decoupled from the display name.

use crate::domain::errors::ValidationError;
use crate::domain::identifiers::ArtistId;
use crate::library::metadata::ExtractedFileMetadata;

/// Music creator or credited performer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Artist {
    /// Stable artist domain identifier.
    pub id: ArtistId,
    /// Display name of the artist.
    pub name: String,
    /// Optional artist biography / descriptive text.
    pub biography: Option<String>,
}

impl Artist {
    /// Constructs and validates a new [`Artist`].
    ///
    /// # Errors
    /// Returns [`ValidationError::EmptyField`] or [`ValidationError::WhitespaceOnly`]
    /// if `name` is empty or blank.
    pub fn new(id: ArtistId, name: impl Into<String>) -> Result<Self, ValidationError> {
        let name = name.into();
        let trimmed = name.trim();
        if trimmed.is_empty() {
            if name.is_empty() {
                return Err(ValidationError::EmptyField {
                    field: "artist.name",
                });
            }
            return Err(ValidationError::WhitespaceOnly {
                field: "artist.name",
            });
        }
        Ok(Self {
            id,
            name,
            biography: None,
        })
    }

    /// Constructs an [`Artist`] for the track performer from library [`ExtractedFileMetadata`].
    ///
    /// Returns `Ok(None)` if the track has no artist tag or if the tag is whitespace-only.
    /// Does NOT introduce synthetic "Unknown Artist" entities.
    pub fn from_extracted_track_artist(
        extracted: &ExtractedFileMetadata,
    ) -> Result<Option<Self>, ValidationError> {
        let name = match extracted.tags().artist.as_deref() {
            Some(n) if !n.trim().is_empty() => n.trim(),
            _ => return Ok(None),
        };
        let id = ArtistId::new(name)?;
        Ok(Some(Self::new(id, name)?))
    }

    /// Constructs an [`Artist`] for the release creator from library [`ExtractedFileMetadata`].
    ///
    /// Returns `Ok(None)` if the track has no `album_artist` tag or if the tag is whitespace-only.
    /// Does NOT introduce synthetic "Unknown Artist" entities.
    pub fn from_extracted_album_artist(
        extracted: &ExtractedFileMetadata,
    ) -> Result<Option<Self>, ValidationError> {
        let name = match extracted.tags().album_artist.as_deref() {
            Some(n) if !n.trim().is_empty() => n.trim(),
            _ => return Ok(None),
        };
        let id = ArtistId::new(name)?;
        Ok(Some(Self::new(id, name)?))
    }

    /// Builder method to attach biography metadata.
    #[must_use]
    pub fn with_biography(mut self, biography: impl Into<String>) -> Self {
        let bio = biography.into();
        if !bio.trim().is_empty() {
            self.biography = Some(bio);
        }
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::decoder::{AudioFileMetadata, AudioTags, CodecType, ContainerType, TrackInfo};
    use crate::library::discovery::{DiscoveredAudioFile, SupportedAudioFormat};
    use std::path::PathBuf;

    #[test]
    fn valid_artist_constructs() {
        let id = ArtistId::new("art-01").unwrap();
        let artist = Artist::new(id.clone(), "Daft Punk")
            .unwrap()
            .with_biography("French electronic duo");
        assert_eq!(artist.id, id);
        assert_eq!(artist.name, "Daft Punk");
        assert_eq!(artist.biography.as_deref(), Some("French electronic duo"));
    }

    #[test]
    fn artist_empty_name_rejected() {
        let id = ArtistId::new("art-01").unwrap();
        let err = Artist::new(id, "").unwrap_err();
        assert_eq!(
            err,
            ValidationError::EmptyField {
                field: "artist.name"
            }
        );
    }

    #[test]
    fn artist_blank_name_rejected() {
        let id = ArtistId::new("art-01").unwrap();
        let err = Artist::new(id, "   \t ").unwrap_err();
        assert_eq!(
            err,
            ValidationError::WhitespaceOnly {
                field: "artist.name"
            }
        );
    }

    #[test]
    fn artist_from_extracted_constructs_track_and_album_artists() {
        let discovered = DiscoveredAudioFile {
            original_path: PathBuf::from("track.flac"),
            normalized_path: "track.flac".to_string(),
            format: SupportedAudioFormat::Flac,
            file_size_bytes: 1000,
        };
        let audio = AudioFileMetadata {
            file_path: "track.flac".to_string(),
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
                title: Some("Song".to_string()),
                artist: Some("Lead Performer".to_string()),
                album_artist: Some("Band Leader".to_string()),
                ..Default::default()
            },
            duration_seconds: None,
            total_frames: None,
        };
        let extracted = ExtractedFileMetadata::new(discovered, audio);

        let track_artist = Artist::from_extracted_track_artist(&extracted)
            .expect("track artist succeeds")
            .expect("track artist is present");
        assert_eq!(track_artist.name, "Lead Performer");
        assert_eq!(track_artist.id.as_str(), "Lead Performer");

        let album_artist = Artist::from_extracted_album_artist(&extracted)
            .expect("album artist succeeds")
            .expect("album artist is present");
        assert_eq!(album_artist.name, "Band Leader");
        assert_eq!(album_artist.id.as_str(), "Band Leader");
    }

    #[test]
    fn artist_from_extracted_returns_none_for_missing_or_blank_tags() {
        let discovered = DiscoveredAudioFile {
            original_path: PathBuf::from("track.flac"),
            normalized_path: "track.flac".to_string(),
            format: SupportedAudioFormat::Flac,
            file_size_bytes: 1000,
        };
        let audio = AudioFileMetadata {
            file_path: "track.flac".to_string(),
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
                artist: Some("  \t ".to_string()), // blank
                album_artist: None,
                ..Default::default()
            },
            duration_seconds: None,
            total_frames: None,
        };
        let extracted = ExtractedFileMetadata::new(discovered, audio);

        assert_eq!(
            Artist::from_extracted_track_artist(&extracted).unwrap(),
            None
        );
        assert_eq!(
            Artist::from_extracted_album_artist(&extracted).unwrap(),
            None
        );
    }
}
