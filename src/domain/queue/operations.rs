//! # SONAR — Queue Operations & Navigation Semantics
//!
//! Implementation of insertion, removal, reordering, and navigation for [`Queue`].
//! Strictly adheres to `docs/development/s6/s6.1/05-QUEUE-DOMAIN-CONTRACT.md`.

use crate::domain::errors::QueueError;
use crate::domain::identifiers::{QueueEntryId, TrackId};
use crate::domain::queue::model::{Queue, QueueEntry};

impl Queue {
    // ------------------------------------------------------------------------
    // Insertion Operations
    // ------------------------------------------------------------------------

    /// Appends a track to the end of the queue.
    ///
    /// Generates and returns a unique [`QueueEntryId`].
    pub fn push(&mut self, track_id: TrackId) -> QueueEntryId {
        let id = self.allocate_id();
        let entry = QueueEntry::new(id.clone(), track_id);
        self.entries.push(entry);
        id
    }

    /// Appends multiple tracks to the end of the queue.
    pub fn extend<I>(&mut self, tracks: I) -> Vec<QueueEntryId>
    where
        I: IntoIterator<Item = TrackId>,
    {
        tracks.into_iter().map(|tid| self.push(tid)).collect()
    }

    /// Inserts a track at the specified 0-based position.
    ///
    /// # Errors
    /// Returns [`QueueError::InvalidPosition`] if `index > len`.
    pub fn insert(&mut self, index: usize, track_id: TrackId) -> Result<QueueEntryId, QueueError> {
        let len = self.entries.len();
        if index > len {
            return Err(QueueError::InvalidPosition {
                position: index,
                len,
            });
        }
        let id = self.allocate_id();
        let entry = QueueEntry::new(id.clone(), track_id);
        self.entries.insert(index, entry);
        Ok(id)
    }

    // ------------------------------------------------------------------------
    // Removal Operations
    // ------------------------------------------------------------------------

    /// Removes a queue entry by its position index.
    ///
    /// # Current Entry Update Rule:
    /// - If the removed entry was the current entry:
    ///   - If a next entry exists at the same index, it becomes current.
    ///   - Else if a previous entry exists, it becomes current.
    ///   - If the queue becomes empty, current becomes `None`.
    /// - If an entry before the current entry was removed, current entry ID is preserved
    ///   (its positional index shifts down by 1).
    ///
    /// # Errors
    /// Returns [`QueueError::InvalidPosition`] if `index >= len`.
    pub fn remove_at(&mut self, index: usize) -> Result<QueueEntry, QueueError> {
        let len = self.entries.len();
        if index >= len {
            return Err(QueueError::InvalidPosition {
                position: index,
                len,
            });
        }

        let is_removing_current = match &self.current_entry_id {
            Some(cur_id) => self.entries[index].id == *cur_id,
            None => false,
        };

        let removed = self.entries.remove(index);

        if is_removing_current {
            if self.entries.is_empty() {
                self.current_entry_id = None;
            } else if index < self.entries.len() {
                // Next entry slid into `index`
                self.current_entry_id = Some(self.entries[index].id.clone());
            } else {
                // Removed entry was the last item; move current to the new last item
                let last_idx = self.entries.len() - 1;
                self.current_entry_id = Some(self.entries[last_idx].id.clone());
            }
        }

        Ok(removed)
    }

    /// Removes a queue entry by its unique [`QueueEntryId`].
    ///
    /// # Errors
    /// Returns [`QueueError::EntryNotFound`] if no matching entry exists.
    pub fn remove_by_id(&mut self, id: &QueueEntryId) -> Result<QueueEntry, QueueError> {
        let index = self
            .entries
            .iter()
            .position(|e| e.id == *id)
            .ok_or_else(|| QueueError::EntryNotFound {
                entry_id: id.to_string(),
            })?;

        self.remove_at(index)
    }

    /// Clears all entries from the queue and resets `current_entry` to `None`.
    pub fn clear(&mut self) {
        self.entries.clear();
        self.current_entry_id = None;
    }

    // ------------------------------------------------------------------------
    // Reordering Operations
    // ------------------------------------------------------------------------

    /// Moves an entry from `from_index` to `to_index`.
    ///
    /// Preserves entry identity and updates `current_entry` pointer transparently.
    ///
    /// # Errors
    /// Returns [`QueueError::InvalidPosition`] if either index is out of bounds.
    pub fn move_entry(&mut self, from_index: usize, to_index: usize) -> Result<(), QueueError> {
        let len = self.entries.len();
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

        let entry = self.entries.remove(from_index);
        self.entries.insert(to_index, entry);
        Ok(())
    }

    // ------------------------------------------------------------------------
    // Navigation Operations
    // ------------------------------------------------------------------------

    /// Selects the first entry in the queue as the active current entry.
    pub fn select_first(&mut self) -> Option<&QueueEntry> {
        if self.entries.is_empty() {
            self.current_entry_id = None;
            None
        } else {
            self.current_entry_id = Some(self.entries[0].id.clone());
            self.entries.first()
        }
    }

    /// Explicitly sets the current entry to the entry matching `id`.
    ///
    /// # Errors
    /// Returns [`QueueError::EntryNotFound`] if no matching entry exists.
    pub fn set_current_entry(&mut self, id: &QueueEntryId) -> Result<(), QueueError> {
        if self.entries.iter().any(|e| e.id == *id) {
            self.current_entry_id = Some(id.clone());
            Ok(())
        } else {
            Err(QueueError::EntryNotFound {
                entry_id: id.to_string(),
            })
        }
    }

    /// Sets the current entry by position index.
    ///
    /// # Errors
    /// Returns [`QueueError::InvalidPosition`] if index is out of bounds.
    pub fn set_current_index(&mut self, index: usize) -> Result<(), QueueError> {
        let len = self.entries.len();
        if index >= len {
            return Err(QueueError::InvalidPosition {
                position: index,
                len,
            });
        }
        self.current_entry_id = Some(self.entries[index].id.clone());
        Ok(())
    }

    /// Advances the current pointer to the next entry in the queue.
    ///
    /// Returns `None` without wrapping when at the end of the queue, or if the queue is empty.
    pub fn advance_next(&mut self) -> Option<&QueueEntry> {
        if self.entries.is_empty() {
            self.current_entry_id = None;
            return None;
        }

        let next_idx = match self.current_index() {
            Some(idx) if idx + 1 < self.entries.len() => idx + 1,
            _ => return None,
        };

        self.current_entry_id = Some(self.entries[next_idx].id.clone());
        Some(&self.entries[next_idx])
    }

    /// Retreats the current pointer to the previous entry in the queue.
    ///
    /// Returns `None` without wrapping when at the first entry, or if the queue is empty.
    pub fn retreat_previous(&mut self) -> Option<&QueueEntry> {
        if self.entries.is_empty() {
            self.current_entry_id = None;
            return None;
        }

        let prev_idx = match self.current_index() {
            Some(idx) if idx > 0 => idx - 1,
            _ => return None,
        };

        self.current_entry_id = Some(self.entries[prev_idx].id.clone());
        Some(&self.entries[prev_idx])
    }

    /// Returns `true` if advancing to a next entry is possible.
    #[must_use]
    pub fn can_advance(&self) -> bool {
        match self.current_index() {
            Some(idx) => idx + 1 < self.entries.len(),
            None => false,
        }
    }

    /// Returns `true` if retreating to a previous entry is possible.
    #[must_use]
    pub fn can_retreat(&self) -> bool {
        match self.current_index() {
            Some(idx) => idx > 0,
            None => false,
        }
    }

    // ------------------------------------------------------------------------
    // Inspection Operations
    // ------------------------------------------------------------------------

    /// Returns the number of entries in the queue.
    #[must_use]
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Returns `true` if the queue contains zero entries.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Returns an immutable slice of all ordered queue entries.
    #[must_use]
    pub fn entries(&self) -> &[QueueEntry] {
        &self.entries
    }

    /// Returns a reference to the active current queue entry, if any.
    #[must_use]
    pub fn current_entry(&self) -> Option<&QueueEntry> {
        let cur_id = self.current_entry_id.as_ref()?;
        self.entries.iter().find(|e| e.id == *cur_id)
    }

    /// Returns the 0-based position index of the active current entry, if any.
    #[must_use]
    pub fn current_index(&self) -> Option<usize> {
        let cur_id = self.current_entry_id.as_ref()?;
        self.entries.iter().position(|e| e.id == *cur_id)
    }

    /// Returns a reference to the next entry relative to the current position, if any.
    #[must_use]
    pub fn next_entry(&self) -> Option<&QueueEntry> {
        let cur_idx = self.current_index()?;
        self.entries.get(cur_idx + 1)
    }

    /// Returns a reference to the previous entry relative to the current position, if any.
    #[must_use]
    pub fn previous_entry(&self) -> Option<&QueueEntry> {
        let cur_idx = self.current_index()?;
        if cur_idx > 0 {
            self.entries.get(cur_idx - 1)
        } else {
            None
        }
    }

    /// Finds an entry by its unique [`QueueEntryId`].
    #[must_use]
    pub fn get(&self, id: &QueueEntryId) -> Option<&QueueEntry> {
        self.entries.iter().find(|e| e.id == *id)
    }
}
