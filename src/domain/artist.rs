//! # SONAR — Artist Domain Model
//!
//! Represents a music creator or credited performer.
//! Identity is decoupled from the display name.

use crate::domain::errors::ValidationError;
use crate::domain::identifiers::ArtistId;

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
}
