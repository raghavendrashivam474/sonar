//! # SONAR — Playlist Domain Model
//!
//! Represents a user-organized, ordered collection of track references.
//! Deterministic ordering with duplicate track support.

use crate::domain::errors::{QueueError, ValidationError};
use crate::domain::identifiers::{PlaylistId, TrackId};

/// User-organized collection of tracks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Playlist {
    /// Stable playlist domain identifier.
    pub id: PlaylistId,
    /// User-assigned name of the playlist.
    pub name: String,
    /// Ordered list of referenced track identifiers.
    tracks: Vec<TrackId>,
}

impl Playlist {
    /// Constructs and validates a new empty [`Playlist`].
    ///
    /// # Errors
    /// Returns [`ValidationError`] if `name` is empty or whitespace-only.
    pub fn new(id: PlaylistId, name: impl Into<String>) -> Result<Self, ValidationError> {
        let name = name.into();
        let trimmed = name.trim();
        if trimmed.is_empty() {
            if name.is_empty() {
                return Err(ValidationError::EmptyField {
                    field: "playlist.name",
                });
            }
            return Err(ValidationError::WhitespaceOnly {
                field: "playlist.name",
            });
        }

        Ok(Self {
            id,
            name,
            tracks: Vec::new(),
        })
    }

    /// Appends a track reference to the end of the playlist.
    pub fn push(&mut self, track_id: TrackId) {
        self.tracks.push(track_id);
    }

    /// Inserts a track reference at the specified 0-based position.
    ///
    /// # Errors
    /// Returns [`QueueError::InvalidPosition`] if `index > len`.
    pub fn insert(&mut self, index: usize, track_id: TrackId) -> Result<(), QueueError> {
        if index > self.tracks.len() {
            return Err(QueueError::InvalidPosition {
                position: index,
                len: self.tracks.len(),
            });
        }
        self.tracks.insert(index, track_id);
        Ok(())
    }

    /// Removes a track reference at the specified index.
    ///
    /// # Errors
    /// Returns [`QueueError::InvalidPosition`] if `index >= len`.
    pub fn remove_at(&mut self, index: usize) -> Result<TrackId, QueueError> {
        if index >= self.tracks.len() {
            return Err(QueueError::InvalidPosition {
                position: index,
                len: self.tracks.len(),
            });
        }
        Ok(self.tracks.remove(index))
    }

    /// Moves a track reference from `from_index` to `to_index`.
    ///
    /// # Errors
    /// Returns [`QueueError::InvalidPosition`] if either index is out of bounds.
    pub fn move_track(&mut self, from_index: usize, to_index: usize) -> Result<(), QueueError> {
        let len = self.tracks.len();
        if from_index >= len {
            return Err(QueueError::InvalidPosition {
                position: from_index,
                len,
            });
        }
        if to_index >= len {
            return Err(QueueError::InvalidPosition {
                position: to_index,
                len,
            });
        }

        if from_index == to_index {
            return Ok(());
        }

        let item = self.tracks.remove(from_index);
        self.tracks.insert(to_index, item);
        Ok(())
    }

    /// Clears all tracks from the playlist.
    pub fn clear(&mut self) {
        self.tracks.clear();
    }

    /// Returns the number of track entries in the playlist.
    #[must_use]
    pub fn len(&self) -> usize {
        self.tracks.len()
    }

    /// Returns whether the playlist contains zero track entries.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.tracks.is_empty()
    }

    /// Returns an immutable slice of the ordered track identifiers.
    #[must_use]
    pub fn tracks(&self) -> &[TrackId] {
        &self.tracks
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn valid_playlist_operations() {
        let pid = PlaylistId::new("pl-01").unwrap();
        let mut playlist = Playlist::new(pid.clone(), "Favorites").unwrap();

        assert_eq!(playlist.id, pid);
        assert_eq!(playlist.name, "Favorites");
        assert!(playlist.is_empty());

        let t1 = TrackId::new("trk-1").unwrap();
        let t2 = TrackId::new("trk-2").unwrap();
        let t3 = TrackId::new("trk-3").unwrap();

        playlist.push(t1.clone());
        playlist.push(t2.clone());
        playlist.push(t1.clone()); // duplicate tracks supported
        assert_eq!(playlist.len(), 3);

        // Insert at beginning
        playlist.insert(0, t3.clone()).unwrap();
        assert_eq!(
            playlist.tracks(),
            &[t3.clone(), t1.clone(), t2.clone(), t1.clone()]
        );

        // Move operation
        playlist.move_track(0, 2).unwrap();
        assert_eq!(
            playlist.tracks(),
            &[t1.clone(), t2.clone(), t3.clone(), t1.clone()]
        );

        // Remove operation
        let removed = playlist.remove_at(1).unwrap();
        assert_eq!(removed, t2);
        assert_eq!(playlist.len(), 3);

        playlist.clear();
        assert!(playlist.is_empty());
    }

    #[test]
    fn playlist_invalid_operations_rejected() {
        let pid = PlaylistId::new("pl-01").unwrap();
        let mut playlist = Playlist::new(pid, "Chill").unwrap();

        let err = playlist.remove_at(0).unwrap_err();
        assert_eq!(
            err,
            QueueError::InvalidPosition {
                position: 0,
                len: 0
            }
        );

        let t1 = TrackId::new("trk-1").unwrap();
        let err = playlist.insert(2, t1).unwrap_err();
        assert_eq!(
            err,
            QueueError::InvalidPosition {
                position: 2,
                len: 0
            }
        );
    }
}
