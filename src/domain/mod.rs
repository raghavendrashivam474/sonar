//! # SONAR — Music Domain Layer
//!
//! Pure music-domain concepts: identities, entities, playback rules, and queue.
//! Depends only on Rust `std` and compiles under `--no-default-features`.

pub mod errors;
pub mod identifiers;

pub use errors::{DomainError, PlaybackDomainError, QueueError, ValidationError};
pub use identifiers::{AlbumId, ArtistId, PlaylistId, QueueEntryId, TrackId};
