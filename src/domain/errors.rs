//! # SONAR - Domain Error Types
//!
//! Typed, infrastructure-independent error hierarchy for the music-domain layer.
//! Conventions follow `crate::decoder::DecoderError`: pure `std` enums with
//! manual `Display` and `std::error::Error` implementations.

use std::fmt;

/// Validation failures for domain entity construction.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ValidationError {
    /// Required text field was empty.
    EmptyField { field: &'static str },
    /// Required text field contained only whitespace.
    WhitespaceOnly { field: &'static str },
    /// Field value failed domain-specific validation.
    InvalidField { field: &'static str, reason: String },
}

impl fmt::Display for ValidationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyField { field } => write!(f, "{field} must not be empty"),
            Self::WhitespaceOnly { field } => write!(f, "{field} must not be blank"),
            Self::InvalidField { field, reason } => write!(f, "invalid {field}: {reason}"),
        }
    }
}

impl std::error::Error for ValidationError {}

/// Queue operation failures.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum QueueError {
    /// Operation requires a non-empty queue.
    EmptyQueue,
    /// No queue entry matches the given identifier.
    EntryNotFound { entry_id: String },
    /// Position is outside valid bounds for the current queue length.
    InvalidPosition { position: usize, len: usize },
    /// Operation requires a selected current entry.
    NoCurrentEntry,
    /// Operation is invalid for the current queue state.
    InvalidOperation { reason: String },
}

impl fmt::Display for QueueError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyQueue => write!(f, "queue is empty"),
            Self::EntryNotFound { entry_id } => write!(f, "queue entry not found: {entry_id}"),
            Self::InvalidPosition { position, len } => {
                write!(f, "invalid queue position {position} for length {len}")
            }
            Self::NoCurrentEntry => write!(f, "no current queue entry selected"),
            Self::InvalidOperation { reason } => write!(f, "invalid queue operation: {reason}"),
        }
    }
}

impl std::error::Error for QueueError {}

/// Playback-domain state transition failures.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PlaybackDomainError {
    /// Transition event is not valid from the current state.
    InvalidTransition { from: String, event: String },
    /// Operation requires a selected track.
    NoTrackSelected,
    /// Operation requires a non-empty queue.
    EmptyQueue,
    /// Operation is invalid for the current playback state.
    InvalidOperation { reason: String },
}

impl fmt::Display for PlaybackDomainError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidTransition { from, event } => {
                write!(f, "invalid playback transition from {from} via {event}")
            }
            Self::NoTrackSelected => write!(f, "no track selected"),
            Self::EmptyQueue => write!(f, "queue is empty"),
            Self::InvalidOperation { reason } => {
                write!(f, "invalid playback operation: {reason}")
            }
        }
    }
}

impl std::error::Error for PlaybackDomainError {}

/// Top-level domain error.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DomainError {
    /// Entity validation failure.
    Validation(ValidationError),
    /// Queue operation failure.
    Queue(QueueError),
    /// Playback-domain failure.
    Playback(PlaybackDomainError),
    /// Duplicate identifier where uniqueness is required.
    DuplicateId { entity: &'static str, id: String },
}

impl fmt::Display for DomainError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Validation(inner) => write!(f, "{inner}"),
            Self::Queue(inner) => write!(f, "{inner}"),
            Self::Playback(inner) => write!(f, "{inner}"),
            Self::DuplicateId { entity, id } => write!(f, "duplicate {entity} id: {id}"),
        }
    }
}

impl std::error::Error for DomainError {}

impl From<ValidationError> for DomainError {
    fn from(value: ValidationError) -> Self {
        Self::Validation(value)
    }
}

impl From<QueueError> for DomainError {
    fn from(value: QueueError) -> Self {
        Self::Queue(value)
    }
}

impl From<PlaybackDomainError> for DomainError {
    fn from(value: PlaybackDomainError) -> Self {
        Self::Playback(value)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validation_display_messages() {
        assert_eq!(
            ValidationError::EmptyField { field: "title" }.to_string(),
            "title must not be empty"
        );
        assert_eq!(
            ValidationError::WhitespaceOnly { field: "name" }.to_string(),
            "name must not be blank"
        );
        assert_eq!(
            ValidationError::InvalidField {
                field: "duration",
                reason: "must be positive".to_string(),
            }
            .to_string(),
            "invalid duration: must be positive"
        );
    }

    #[test]
    fn queue_display_messages() {
        assert_eq!(QueueError::EmptyQueue.to_string(), "queue is empty");
        assert_eq!(
            QueueError::EntryNotFound {
                entry_id: "q-1".to_string(),
            }
            .to_string(),
            "queue entry not found: q-1"
        );
        assert_eq!(
            QueueError::InvalidPosition {
                position: 5,
                len: 2
            }
            .to_string(),
            "invalid queue position 5 for length 2"
        );
        assert_eq!(
            QueueError::NoCurrentEntry.to_string(),
            "no current queue entry selected"
        );
    }

    #[test]
    fn playback_display_messages() {
        assert_eq!(
            PlaybackDomainError::InvalidTransition {
                from: "Empty".to_string(),
                event: "Pause".to_string(),
            }
            .to_string(),
            "invalid playback transition from Empty via Pause"
        );
        assert_eq!(
            PlaybackDomainError::NoTrackSelected.to_string(),
            "no track selected"
        );
    }

    #[test]
    fn domain_from_conversions_preserve_inner() {
        let inner = ValidationError::EmptyField { field: "title" };
        let domain = DomainError::from(inner.clone());
        assert_eq!(domain, DomainError::Validation(inner));

        let inner = QueueError::EmptyQueue;
        let domain = DomainError::from(inner.clone());
        assert_eq!(domain, DomainError::Queue(inner));

        let inner = PlaybackDomainError::NoTrackSelected;
        let domain = DomainError::from(inner.clone());
        assert_eq!(domain, DomainError::Playback(inner));
    }

    #[test]
    fn domain_errors_are_std_errors() {
        let err: Box<dyn std::error::Error> = Box::new(DomainError::DuplicateId {
            entity: "track",
            id: "t-1".to_string(),
        });
        assert!(err.to_string().contains("t-1"));
    }
}
