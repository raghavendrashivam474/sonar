//! # SONAR — Album Domain Model
//!
//! Represents a collection of music tracks.

use crate::domain::errors::ValidationError;
use crate::domain::identifiers::{AlbumId, ArtistId};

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
}
