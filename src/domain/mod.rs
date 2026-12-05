//! # SONAR — Music Domain Layer
//!
//! Pure music-domain concepts: identities, entities, playback rules, and queue.
//! Depends only on Rust `std` and compiles under `--no-default-features`.

pub mod album;
pub mod artist;
pub mod errors;
pub mod identifiers;
pub mod playback;
pub mod playlist;
pub mod queue;
pub mod track;

pub use album::Album;
pub use artist::Artist;
pub use errors::{DomainError, PlaybackDomainError, QueueError, ValidationError};
pub use identifiers::{AlbumId, ArtistId, PlaylistId, QueueEntryId, TrackId};
pub use playback::{PlaybackContext, PlaybackDomainState, PlaybackTransitionEvent};
pub use playlist::Playlist;
pub use queue::{Queue, QueueEntry};
pub use track::{Track, TrackSource};
