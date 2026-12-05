#![doc = "SONAR - Music Domain Layer"]
#![doc = "Pure music-domain concepts: identities, entities, playback rules, and queue."]
#![doc = "Depends only on Rust std and must compile under no-default-features."]

pub mod errors;

pub use errors::{DomainError, PlaybackDomainError, QueueError, ValidationError};
