//! # SONAR — Queue Foundation Unit & Contract Verification Suite

use crate::domain::errors::QueueError;
use crate::domain::identifiers::TrackId;
use crate::domain::queue::model::Queue;

#[test]
fn empty_queue_construction() {
    let q = Queue::new();
    assert_eq!(q.len(), 0);
    assert!(q.is_empty());
    assert!(q.current_entry().is_none());
    assert!(q.current_index().is_none());
    assert!(q.next_entry().is_none());
    assert!(q.previous_entry().is_none());
    assert!(!q.can_advance());
    assert!(!q.can_retreat());
}

#[test]
fn single_entry_insertion_and_selection() {
    let mut q = Queue::new();
    let t1 = TrackId::new("trk-1").unwrap();
    let qid = q.push(t1.clone());

    assert_eq!(q.len(), 1);
    assert!(!q.is_empty());
    assert!(q.current_entry().is_none()); // Insertion does not auto-select

    let selected = q.select_first().unwrap();
    assert_eq!(selected.id, qid);
    assert_eq!(selected.track_id, t1);
    assert_eq!(q.current_index(), Some(0));
    assert!(!q.can_advance());
    assert!(!q.can_retreat());
}

#[test]
fn multiple_entry_insertion_and_duplicates() {
    let mut q = Queue::new();
    let t1 = TrackId::new("trk-1").unwrap();
    let t2 = TrackId::new("trk-2").unwrap();

    let id1 = q.push(t1.clone());
    let id2 = q.push(t2.clone());
    let id3 = q.push(t1.clone()); // duplicate track allowed

    assert_eq!(q.len(), 3);
    assert_ne!(id1, id3); // distinct QueueEntryIds despite identical TrackId
    assert_eq!(q.entries()[0].id, id1);
    assert_eq!(q.entries()[1].id, id2);
    assert_eq!(q.entries()[2].id, id3);
}

#[test]
fn insertion_at_beginning_middle_and_end() {
    let mut q = Queue::new();
    let t1 = TrackId::new("trk-1").unwrap();
    let t2 = TrackId::new("trk-2").unwrap();
    let t3 = TrackId::new("trk-3").unwrap();
    let t4 = TrackId::new("trk-4").unwrap();

    q.push(t1.clone()); // [t1]
    q.push(t2.clone()); // [t1, t2]

    // Insert at beginning (index 0)
    let id_start = q.insert(0, t3.clone()).unwrap(); // [t3, t1, t2]
    assert_eq!(q.entries()[0].id, id_start);
    assert_eq!(q.entries()[0].track_id, t3);

    // Insert in middle (index 2)
    let id_mid = q.insert(2, t4.clone()).unwrap(); // [t3, t1, t4, t2]
    assert_eq!(q.entries()[2].id, id_mid);
    assert_eq!(q.entries()[2].track_id, t4);

    // Insert at end (index len)
    let id_end = q.insert(4, t1.clone()).unwrap(); // [t3, t1, t4, t2, t1]
    assert_eq!(q.entries()[4].id, id_end);
    assert_eq!(q.len(), 5);
}

#[test]
fn invalid_insertion_position_returns_error_safely() {
    let mut q = Queue::new();
    let t1 = TrackId::new("trk-1").unwrap();
    let err = q.insert(2, t1).unwrap_err();
    assert_eq!(
        err,
        QueueError::InvalidPosition {
            position: 2,
            len: 0
        }
    );
    assert_eq!(q.len(), 0); // state unchanged
}

#[test]
fn removal_by_id_and_not_found_safety() {
    let mut q = Queue::new();
    let t1 = TrackId::new("trk-1").unwrap();
    let id1 = q.push(t1);

    let removed = q.remove_by_id(&id1).unwrap();
    assert_eq!(removed.id, id1);
    assert!(q.is_empty());

    // Removal of non-existent ID fails safely
    let err = q.remove_by_id(&id1).unwrap_err();
    assert_eq!(
        err,
        QueueError::EntryNotFound {
            entry_id: id1.to_string()
        }
    );
}

#[test]
fn removal_of_current_entry_advances_or_retreats() {
    let mut q = Queue::new();
    let t1 = TrackId::new("trk-1").unwrap();
    let t2 = TrackId::new("trk-2").unwrap();
    let t3 = TrackId::new("trk-3").unwrap();

    let id1 = q.push(t1);
    let id2 = q.push(t2);
    let id3 = q.push(t3);

    // 1. Current is middle entry (id2); removing id2 advances current to id3
    q.set_current_entry(&id2).unwrap();
    assert_eq!(q.current_index(), Some(1));
    q.remove_by_id(&id2).unwrap();
    assert_eq!(q.current_entry().unwrap().id, id3);
    assert_eq!(q.current_index(), Some(1));

    // 2. Current is now last entry (id3); removing id3 retreats current to id1
    q.remove_by_id(&id3).unwrap();
    assert_eq!(q.current_entry().unwrap().id, id1);
    assert_eq!(q.current_index(), Some(0));

    // 3. Removing sole remaining entry resets current to None
    q.remove_by_id(&id1).unwrap();
    assert!(q.is_empty());
    assert!(q.current_entry().is_none());
}

#[test]
fn removal_before_current_entry_preserves_current_identity() {
    let mut q = Queue::new();
    let t1 = TrackId::new("trk-1").unwrap();
    let t2 = TrackId::new("trk-2").unwrap();
    let t3 = TrackId::new("trk-3").unwrap();

    let id1 = q.push(t1);
    let _id2 = q.push(t2);
    let id3 = q.push(t3);

    q.set_current_entry(&id3).unwrap();
    assert_eq!(q.current_index(), Some(2));

    // Remove entry at index 0 (before current)
    q.remove_by_id(&id1).unwrap();
    assert_eq!(q.current_entry().unwrap().id, id3);
    assert_eq!(q.current_index(), Some(1)); // positional index shifted safely
}

#[test]
fn clear_resets_queue_and_current_entry() {
    let mut q = Queue::new();
    let t1 = TrackId::new("trk-1").unwrap();
    q.push(t1);
    q.select_first();
    assert!(q.current_entry().is_some());

    q.clear();
    assert!(q.is_empty());
    assert!(q.current_entry().is_none());
}

#[test]
fn reordering_preserves_identities_and_relative_order() {
    let mut q = Queue::new();
    let t1 = TrackId::new("trk-1").unwrap();
    let t2 = TrackId::new("trk-2").unwrap();
    let t3 = TrackId::new("trk-3").unwrap();

    let id1 = q.push(t1);
    let id2 = q.push(t2);
    let id3 = q.push(t3);

    q.set_current_entry(&id2).unwrap();

    // Move first entry to last position: [id1, id2, id3] -> [id2, id3, id1]
    q.move_entry(0, 2).unwrap();

    assert_eq!(q.entries()[0].id, id2);
    assert_eq!(q.entries()[1].id, id3);
    assert_eq!(q.entries()[2].id, id1);
    // Current entry id2 is now at index 0
    assert_eq!(q.current_entry().unwrap().id, id2);
    assert_eq!(q.current_index(), Some(0));

    // Moving with out-of-bounds indices fails safely
    let err = q.move_entry(0, 99).unwrap_err();
    assert_eq!(
        err,
        QueueError::InvalidPosition {
            position: 99,
            len: 3
        }
    );
}

#[test]
fn next_and_previous_navigation_boundary_rules() {
    let mut q = Queue::new();
    let t1 = TrackId::new("trk-1").unwrap();
    let t2 = TrackId::new("trk-2").unwrap();

    let id1 = q.push(t1);
    let id2 = q.push(t2);

    // Initial state: no current entry selected
    assert!(q.advance_next().is_none());
    assert!(q.retreat_previous().is_none());

    q.select_first(); // at id1 (index 0)
    assert!(q.can_advance());
    assert!(!q.can_retreat());
    assert_eq!(q.next_entry().unwrap().id, id2);
    assert!(q.previous_entry().is_none());

    // Retreat at first entry returns None and does not wrap
    assert!(q.retreat_previous().is_none());
    assert_eq!(q.current_entry().unwrap().id, id1);

    // Advance to id2 (index 1)
    let advanced = q.advance_next().unwrap();
    assert_eq!(advanced.id, id2);
    assert!(!q.can_advance());
    assert!(q.can_retreat());
    assert!(q.next_entry().is_none());
    assert_eq!(q.previous_entry().unwrap().id, id1);

    // Advance at last entry returns None and does not wrap
    assert!(q.advance_next().is_none());
    assert_eq!(q.current_entry().unwrap().id, id2);

    // Retreat back to id1
    let retreated = q.retreat_previous().unwrap();
    assert_eq!(retreated.id, id1);
    assert_eq!(q.current_index(), Some(0));
}
