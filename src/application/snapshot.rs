//! # SONAR — Application Queue & Playback Snapshots
//!
//! Provides point-in-time, read-only views of the active queue and track states.

use crate::domain::identifiers::QueueEntryId;
use crate::domain::Track;

/// Point-in-time snapshot of an individual entry in the application queue.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QueueEntrySnapshot {
    /// Unique identity for this queue slot.
    pub id: QueueEntryId,
    /// Domain track metadata and source information.
    pub track: Track,
    /// 0-based position within the queue.
    pub position: usize,
    /// Whether this entry is currently the active entry.
    pub is_current: bool,
}

/// Point-in-time snapshot of the overall application playback queue.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QueueSnapshot {
    /// Ordered list of queue entry snapshots.
    pub entries: Vec<QueueEntrySnapshot>,
    /// Unique ID of the currently selected entry, if any.
    pub current_entry_id: Option<QueueEntryId>,
    /// 0-based index of the currently selected entry, if any.
    pub current_index: Option<usize>,
    /// Whether forward advancement is possible without wrapping.
    pub can_advance: bool,
    /// Whether backward retreat is possible without wrapping.
    pub can_retreat: bool,
    /// Total number of tracks in the queue.
    pub total_tracks: usize,
}

impl QueueSnapshot {
    /// Creates an empty initial queue snapshot.
    #[must_use]
    pub fn empty() -> Self {
        Self {
            entries: Vec::new(),
            current_entry_id: None,
            current_index: None,
            can_advance: false,
            can_retreat: false,
            total_tracks: 0,
        }
    }
}
