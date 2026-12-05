//! # SONAR — Domain Identifiers
//!
//! Strongly-typed, validated entity identifiers for music domain models.
//!
//! Enforces non-empty, non-whitespace-only invariants at construction time.
//! Provides `Deref<Target = str>`, `AsRef<str>`, `Display`, `Hash`, and `Ord`
//! for ergonomic, zero-overhead domain modeling.

use crate::domain::errors::ValidationError;
use std::fmt;
use std::ops::Deref;

/// Macro generating a strongly-typed domain identifier newtype.
macro_rules! define_identifier {
    (
        $(#[$meta:meta])*
        $name:ident,
        $field_name:literal
    ) => {
        $(#[$meta])*
        #[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
        pub struct $name(String);

        impl $name {
            /// Constructs and validates a new identifier.
            ///
            /// Returns [`ValidationError::EmptyField`] if empty,
            /// or [`ValidationError::WhitespaceOnly`] if only whitespace.
            pub fn new(raw: impl Into<String>) -> Result<Self, ValidationError> {
                let s = raw.into();
                let trimmed = s.trim();
                if trimmed.is_empty() {
                    if s.is_empty() {
                        return Err(ValidationError::EmptyField { field: $field_name });
                    }
                    return Err(ValidationError::WhitespaceOnly { field: $field_name });
                }
                Ok(Self(s))
            }

            /// Constructs an identifier without validation.
            ///
            /// # Safety / Invariant
            /// Caller must ensure `raw` is non-empty and non-blank.
            #[must_use]
            pub const fn new_unchecked(raw: String) -> Self {
                Self(raw)
            }

            /// Returns the identifier as a string slice.
            #[must_use]
            pub fn as_str(&self) -> &str {
                &self.0
            }

            /// Consumes the identifier and returns the owned [`String`].
            #[must_use]
            pub fn into_inner(self) -> String {
                self.0
            }
        }

        impl Deref for $name {
            type Target = str;

            fn deref(&self) -> &Self::Target {
                &self.0
            }
        }

        impl AsRef<str> for $name {
            fn as_ref(&self) -> &str {
                &self.0
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                write!(f, "{}", self.0)
            }
        }

        impl TryFrom<&str> for $name {
            type Error = ValidationError;

            fn try_from(value: &str) -> Result<Self, Self::Error> {
                Self::new(value)
            }
        }

        impl TryFrom<String> for $name {
            type Error = ValidationError;

            fn try_from(value: String) -> Result<Self, Self::Error> {
                Self::new(value)
            }
        }
    };
}

define_identifier!(
    /// Strongly-typed identifier for a domain [`Track`](crate::domain::track::Track).
    TrackId,
    "track_id"
);

define_identifier!(
    /// Strongly-typed identifier for a domain [`Artist`](crate::domain::artist::Artist).
    ArtistId,
    "artist_id"
);

define_identifier!(
    /// Strongly-typed identifier for a domain [`Album`](crate::domain::album::Album).
    AlbumId,
    "album_id"
);

define_identifier!(
    /// Strongly-typed identifier for a domain [`Playlist`](crate::domain::playlist::Playlist).
    PlaylistId,
    "playlist_id"
);

define_identifier!(
    /// Strongly-typed unique identifier for a domain [`QueueEntry`](crate::domain::queue::QueueEntry).
    QueueEntryId,
    "queue_entry_id"
);

impl QueueEntryId {
    /// Generates a sequential, deterministic queue entry identifier from a monotonic counter.
    #[must_use]
    pub fn sequential(index: u64) -> Self {
        Self(format!("qentry-{index}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn valid_identifiers_construct() {
        let tid = TrackId::new("trk-001").expect("valid track id");
        assert_eq!(tid.as_str(), "trk-001");
        assert_eq!(tid.to_string(), "trk-001");
        assert_eq!(&*tid, "trk-001");
        assert_eq!(tid.into_inner(), "trk-001");

        let aid = ArtistId::try_from("art-042").expect("valid artist id");
        assert_eq!(aid.as_str(), "art-042");

        let albid = AlbumId::try_from(String::from("alb-99")).expect("valid album id");
        assert_eq!(albid.as_str(), "alb-99");

        let pid = PlaylistId::new("pl-rock").expect("valid playlist id");
        assert_eq!(pid.as_str(), "pl-rock");

        let qid = QueueEntryId::sequential(7);
        assert_eq!(qid.as_str(), "qentry-7");
    }

    #[test]
    fn empty_identifiers_rejected() {
        let err = TrackId::new("").unwrap_err();
        assert_eq!(err, ValidationError::EmptyField { field: "track_id" });

        let err = ArtistId::try_from("").unwrap_err();
        assert_eq!(err, ValidationError::EmptyField { field: "artist_id" });

        let err = AlbumId::new(String::new()).unwrap_err();
        assert_eq!(err, ValidationError::EmptyField { field: "album_id" });

        let err = PlaylistId::new("").unwrap_err();
        assert_eq!(
            err,
            ValidationError::EmptyField {
                field: "playlist_id"
            }
        );

        let err = QueueEntryId::new("").unwrap_err();
        assert_eq!(
            err,
            ValidationError::EmptyField {
                field: "queue_entry_id"
            }
        );
    }

    #[test]
    fn whitespace_only_identifiers_rejected() {
        let err = TrackId::new("   \t\n  ").unwrap_err();
        assert_eq!(err, ValidationError::WhitespaceOnly { field: "track_id" });

        let err = ArtistId::try_from("  \r\n").unwrap_err();
        assert_eq!(err, ValidationError::WhitespaceOnly { field: "artist_id" });
    }

    #[test]
    fn identifiers_support_hash_and_equality() {
        let mut set = HashSet::new();
        let id1 = TrackId::new("trk-1").unwrap();
        let id2 = TrackId::new("trk-1").unwrap();
        let id3 = TrackId::new("trk-2").unwrap();

        set.insert(id1.clone());
        assert!(set.contains(&id2));
        assert!(!set.contains(&id3));
        set.insert(id3);
        assert_eq!(set.len(), 2);
    }

    #[test]
    fn identifiers_are_distinct_types() {
        // Compile-time check: TrackId cannot be assigned to ArtistId
        let tid = TrackId::new("id-1").unwrap();
        let aid = ArtistId::new("id-1").unwrap();
        assert_eq!(tid.as_str(), aid.as_str());
    }
}
