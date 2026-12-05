//! # SONAR — Queue Model
//!
//! Ordered sequence of playback queue entries with distinct identity.

use crate::domain::identifiers::{QueueEntryId, TrackId};

/// An individual playable entry in the playback queue.
///
/// Each queue entry has a unique [`QueueEntryId`], allowing the same [`TrackId`]
/// to appear multiple times in the queue without ambiguity.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QueueEntry {
    /// Unique identifier for this specific queue occurrence.
    pub id: QueueEntryId,
    /// Reference to the underlying playable domain track.
    pub track_id: TrackId,
}

impl QueueEntry {
    /// Constructs a new [`QueueEntry`].
    #[must_use]
    pub const fn new(id: QueueEntryId, track_id: TrackId) -> Self {
        Self { id, track_id }
    }
}

/// Invariant-enforcing music playback queue.
///
/// Manages an ordered collection of [`QueueEntry`] instances, tracks the
/// active entry pointer via [`QueueEntryId`], and assigns sequential identifiers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Queue {
    pub(crate) entries: Vec<QueueEntry>,
    pub(crate) current_entry_id: Option<QueueEntryId>,
    pub(crate) next_entry_counter: u64,
}

impl Default for Queue {
    fn default() -> Self {
        Self::new()
    }
}

impl Queue {
    /// Constructs an empty [`Queue`].
    #[must_use]
    pub const fn new() -> Self {
        Self {
            entries: Vec::new(),
            current_entry_id: None,
            next_entry_counter: 1,
        }
    }

    /// Allocates the next sequential [`QueueEntryId`].
    pub(crate) fn allocate_id(&mut self) -> QueueEntryId {
        let id = QueueEntryId::sequential(self.next_entry_counter);
        self.next_entry_counter = self.next_entry_counter.saturating_add(1);
        id
    }
}
