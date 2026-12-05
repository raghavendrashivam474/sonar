//! # SONAR — Album Domain Model
//!
//! Represents a collection of music tracks.

use crate::domain::errors::ValidationError;
use crate::domain::identifiers::{AlbumId, ArtistId};
use crate::library::metadata::ExtractedFileMetadata;

/// A collection or release of music tracks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Album {
    /// Stable album domain identifier.
    pub id: AlbumId,
    /// Title of the album.
    pub title: String,
    /// Primary or credited artist associations.
    pub artists: Vec<ArtistId>,
    /// Optional release year.
    pub release_year: Option<u32>,
    /// Optional album artwork URI or path.
    pub artwork_uri: Option<String>,
}

impl Album {
    /// Constructs and validates a new [`Album`].
    ///
    /// # Errors
    /// Returns [`ValidationError`] if `title` is empty or whitespace-only.
    pub fn new(id: AlbumId, title: impl Into<String>) -> Result<Self, ValidationError> {
        let title = title.into();
        let trimmed = title.trim();
        if trimmed.is_empty() {
            if title.is_empty() {
                return Err(ValidationError::EmptyField {
                    field: "album.title",
                });
            }
            return Err(ValidationError::WhitespaceOnly {
                field: "album.title",
            });
        }
        Ok(Self {
            id,
            title,
            artists: Vec::new(),
            release_year: None,
            artwork_uri: None,
        })
    }

    /// Derives a deterministic, collision-resistant [`AlbumId`] from an album title
    /// and an optional artist name.
    ///
    /// Uses length-prefixed namespacing to prevent delimiter collisions and cross-namespace spoofing:
    /// - With artist: `"A:<artist_len>:<artist><title_len>:<title>"`
    /// - Without artist: `"N:<title_len>:<title>"`
    ///
    /// # Errors
    /// Returns [`ValidationError`] if `album_title` is empty or whitespace-only.
    pub fn derive_id(
        album_title: &str,
        artist_name: Option<&str>,
    ) -> Result<AlbumId, ValidationError> {
        let trimmed_title = album_title.trim();
        if trimmed_title.is_empty() {
            if album_title.is_empty() {
                return Err(ValidationError::EmptyField {
                    field: "album.title",
                });
            }
            return Err(ValidationError::WhitespaceOnly {
                field: "album.title",
            });
        }

        let artist_trimmed = artist_name.map(str::trim).filter(|s| !s.is_empty());
        match artist_trimmed {
            Some(artist) => {
                let id_str = format!(
                    "A:{}:{}{}:{}",
                    artist.len(),
                    artist,
                    trimmed_title.len(),
                    trimmed_title
                );
                AlbumId::new(id_str)
            }
            None => {
                let id_str = format!("N:{}:{}", trimmed_title.len(), trimmed_title);
                AlbumId::new(id_str)
            }
        }
    }

    /// Constructs an [`Album`] domain entity from library [`ExtractedFileMetadata`].
    ///
    /// Returns `Ok(None)` if the track has no `album` tag or if the album tag is blank.
    ///
    /// Resolves artist association with strict distinction:
    /// - Uses `album_artist` if present and non-blank; otherwise falls back to `artist`.
    /// - Derives collision-resistant `AlbumId` via [`Self::derive_id`].
    /// - Associates the resolved artist with [`Album::with_artist`].
    /// - Does NOT introduce synthetic "Unknown Artist" entities if artist tags are missing.
    /// - Sets release year from `tags.year` if present.
    pub fn from_extracted(
        extracted: &ExtractedFileMetadata,
    ) -> Result<Option<Self>, ValidationError> {
        let tags = extracted.tags();
        let album_title = match tags.album.as_deref() {
            Some(title) if !title.trim().is_empty() => title.trim(),
            _ => return Ok(None),
        };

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

        let album_id = Self::derive_id(album_title, effective_artist)?;
        let mut album = Self::new(album_id, album_title)?;

        if let Some(artist_name) = effective_artist {
            if let Ok(artist_id) = ArtistId::new(artist_name) {
                album = album.with_artist(artist_id);
            }
        }

        if let Some(year) = tags.year {
            album = album.with_release_year(year);
        }

        Ok(Some(album))
    }

    /// Builder method to associate an artist identifier.
    #[must_use]
    pub fn with_artist(mut self, artist_id: ArtistId) -> Self {
        if !self.artists.contains(&artist_id) {
            self.artists.push(artist_id);
        }
        self
    }

    /// Builder method to set release year.
    #[must_use]
    pub fn with_release_year(mut self, year: u32) -> Self {
        self.release_year = Some(year);
        self
    }

    /// Builder method to set artwork URI.
    #[must_use]
    pub fn with_artwork_uri(mut self, uri: impl Into<String>) -> Self {
        let s = uri.into();
        if !s.trim().is_empty() {
            self.artwork_uri = Some(s);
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
    fn valid_album_constructs() {
        let id = AlbumId::new("alb-01").unwrap();
        let art_id = ArtistId::new("art-01").unwrap();
        let album = Album::new(id.clone(), "Discovery")
            .unwrap()
            .with_artist(art_id.clone())
            .with_release_year(2001)
            .with_artwork_uri("file:///cover.jpg");

        assert_eq!(album.id, id);
        assert_eq!(album.title, "Discovery");
        assert_eq!(album.artists, vec![art_id]);
        assert_eq!(album.release_year, Some(2001));
        assert_eq!(album.artwork_uri.as_deref(), Some("file:///cover.jpg"));
    }

    #[test]
    fn album_empty_title_rejected() {
        let id = AlbumId::new("alb-01").unwrap();
        let err = Album::new(id, "").unwrap_err();
        assert_eq!(
            err,
            ValidationError::EmptyField {
                field: "album.title"
            }
        );
    }

    #[test]
    fn album_deduplicates_artists() {
        let id = AlbumId::new("alb-01").unwrap();
        let art_id = ArtistId::new("art-01").unwrap();
        let album = Album::new(id, "Discovery")
            .unwrap()
            .with_artist(art_id.clone())
            .with_artist(art_id.clone());

        assert_eq!(album.artists.len(), 1);
    }

    #[test]
    fn derive_id_avoids_identical_title_collisions() {
        let id_queen = Album::derive_id("Greatest Hits", Some("Queen")).unwrap();
        let id_foo = Album::derive_id("Greatest Hits", Some("Foo Fighters")).unwrap();
        let id_unknown = Album::derive_id("Greatest Hits", None).unwrap();

        assert_eq!(id_queen.as_str(), "A:5:Queen13:Greatest Hits");
        assert_eq!(id_foo.as_str(), "A:12:Foo Fighters13:Greatest Hits");
        assert_eq!(id_unknown.as_str(), "N:13:Greatest Hits");

        assert_ne!(id_queen, id_foo);
        assert_ne!(id_queen, id_unknown);
        assert_ne!(id_foo, id_unknown);
    }

    #[test]
    fn derive_id_rejects_empty_or_blank_title() {
        assert_eq!(
            Album::derive_id("", Some("Artist")).unwrap_err(),
            ValidationError::EmptyField {
                field: "album.title"
            }
        );
        assert_eq!(
            Album::derive_id("   \t ", Some("Artist")).unwrap_err(),
            ValidationError::WhitespaceOnly {
                field: "album.title"
            }
        );
    }

    #[test]
    fn from_extracted_populates_album_and_distinguishes_album_artist() {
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
                artist: Some("Featured Guest".to_string()), // track artist
                album_artist: Some("Main Creator".to_string()), // album artist
                album: Some("Masterpiece".to_string()),
                year: Some(2024),
                ..Default::default()
            },
            duration_seconds: Some(180.0),
            total_frames: Some(7938000),
        };
        let extracted = ExtractedFileMetadata::new(discovered, audio);

        let album = Album::from_extracted(&extracted)
            .expect("extraction succeeds")
            .expect("album is present");

        assert_eq!(album.id.as_str(), "A:12:Main Creator11:Masterpiece");
        assert_eq!(album.title, "Masterpiece");
        assert_eq!(album.artists, vec![ArtistId::new("Main Creator").unwrap()]);
        assert_eq!(album.release_year, Some(2024));
    }

    #[test]
    fn from_extracted_falls_back_to_track_artist_when_album_artist_missing() {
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
                artist: Some("Solo Artist".to_string()),
                album_artist: None,
                album: Some("Solo Album".to_string()),
                ..Default::default()
            },
            duration_seconds: None,
            total_frames: None,
        };
        let extracted = ExtractedFileMetadata::new(discovered, audio);

        let album = Album::from_extracted(&extracted)
            .expect("extraction succeeds")
            .expect("album is present");

        assert_eq!(album.id.as_str(), "A:11:Solo Artist10:Solo Album");
        assert_eq!(album.artists, vec![ArtistId::new("Solo Artist").unwrap()]);
    }

    #[test]
    fn from_extracted_returns_none_when_album_missing() {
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
                title: Some("Single Track".to_string()),
                artist: Some("Artist".to_string()),
                album: None,
                ..Default::default()
            },
            duration_seconds: None,
            total_frames: None,
        };
        let extracted = ExtractedFileMetadata::new(discovered, audio);

        let album = Album::from_extracted(&extracted).expect("extraction succeeds");
        assert_eq!(album, None);
    }
}
