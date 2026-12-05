//! # SONAR — Application Layer Errors
//!
//! Strongly-typed errors for application-level orchestration,
//! bridging domain validation, queue manipulation, and audio engine execution.

use crate::domain::errors::{DomainError, PlaybackDomainError, QueueError, ValidationError};
use std::fmt;

/// Errors arising from application-level orchestration.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ApplicationError {
    /// Domain validation failure.
    Validation(ValidationError),
    /// Queue domain failure.
    Queue(QueueError),
    /// Playback domain state machine failure.
    PlaybackDomain(PlaybackDomainError),
    /// Audio execution engine failure.
    Engine(String),
    /// Track referenced in queue is missing from registry.
    TrackNotFound(String),
    /// Navigation boundary reached (e.g. at end of queue).
    NavigationBoundary(String),
}

impl fmt::Display for ApplicationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Validation(e) => write!(f, "Validation error: {e}"),
            Self::Queue(e) => write!(f, "Queue error: {e}"),
            Self::PlaybackDomain(e) => write!(f, "Playback domain error: {e}"),
            Self::Engine(e) => write!(f, "Audio engine error: {e}"),
            Self::TrackNotFound(id) => write!(f, "Track not found in registry: {id}"),
            Self::NavigationBoundary(msg) => write!(f, "Navigation boundary: {msg}"),
        }
    }
}

impl std::error::Error for ApplicationError {}

impl From<ValidationError> for ApplicationError {
    fn from(e: ValidationError) -> Self {
        Self::Validation(e)
    }
}

impl From<QueueError> for ApplicationError {
    fn from(e: QueueError) -> Self {
        Self::Queue(e)
    }
}

impl From<PlaybackDomainError> for ApplicationError {
    fn from(e: PlaybackDomainError) -> Self {
        Self::PlaybackDomain(e)
    }
}

impl From<DomainError> for ApplicationError {
    fn from(e: DomainError) -> Self {
        match e {
            DomainError::Validation(v) => Self::Validation(v),
            DomainError::Queue(q) => Self::Queue(q),
            DomainError::Playback(p) => Self::PlaybackDomain(p),
            DomainError::DuplicateId { entity, id } => {
                Self::Engine(format!("Duplicate {entity} id: {id}"))
            }
        }
    }
}
