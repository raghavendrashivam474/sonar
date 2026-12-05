//! # SONAR — Application Layer
//!
//! Orchestrates the domain queue, playback context, and audio execution engine.

pub mod coordinator;
pub mod errors;
pub mod snapshot;

pub use coordinator::PlaybackCoordinator;
pub use errors::ApplicationError;
pub use snapshot::{QueueEntrySnapshot, QueueSnapshot};

pub mod library;
pub use library::{LibraryScanSummary, LibraryService, LibraryServiceError};
