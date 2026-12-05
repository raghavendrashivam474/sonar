
SONAR - S6.1 Queue Domain Contract & Semantics
Sprint: S6.1 - Domain Models & Queue Foundation
Module: src/domain/queue

1. Core Model
QueueEntry:
id: QueueEntryId - Unique per queue instance entry (even when referencing the same TrackId).
track_id: TrackId - Reference to the domain Track.
Queue:
Maintains an ordered Vec of QueueEntry, current_entry: Option<QueueEntryId>, and a deterministic monotonic entry-id generator.
2. Explicit Edge-Case Semantics
#Question / ScenarioContracted Behavior
1Can the same Track appear more than once in the queue?Yes. Duplicate TrackId entries are allowed.
2Is each queue entry uniquely identifiable when referencing the same Track?Yes. Every added/inserted track receives a distinct QueueEntryId.
3What happens when the current entry is removed?If a next entry exists after the removed entry, current_entry advances to it. Otherwise current_entry moves to the new last entry. If the queue becomes empty, current_entry becomes None.
4What happens when an entry before the current entry is removed?current_entry tracks QueueEntryId (not a raw index), so it keeps pointing to the same QueueEntryId while its positional index shifts down by one.
5What happens when the queue is cleared?All entries are removed and current_entry is reset to None.
6What happens when an entry is moved across the current position?Both the moved entry and the current entry preserve their QueueEntryIds. The current logical item is unchanged; relative order of unaffected entries is preserved.
7Does reaching the end of the queue wrap around or stop?Stops by default. advance_next() at the last entry returns None without wrapping.
8What does previous mean when the current entry is the first entry?previous_entry() at index 0 returns None and leaves current_entry unchanged.
9Is queue navigation allowed when no current entry is selected?Inspection methods safely return None. Explicit selection (select_first(), set_current_entry(id)) establishes a current entry.
10What happens on invalid operations (out-of-bounds index, unknown QueueEntryId)?Returns a typed Err(DomainError::Queue(...)) (InvalidPosition, EntryNotFound, EmptyQueue) and leaves queue state completely unchanged (strong exception safety).
3. Required Operations
Insertion: add track, add multiple tracks, insert at position, append to end.
Removal: remove by id, remove by position, clear.
Reordering: move entry from position to position, preserving entry identity and relative order of unaffected entries.
Navigation: current entry, next entry, previous entry, set current entry, can-advance / can-retreat queries.
Inspection: length, is_empty, ordered entries, entry by id.
4. Separation Guarantees
The queue does NOT: open audio files, decode tracks, start CPAL streams, perform audio rendering, call Flutter APIs, perform filesystem scans, persist data, or instantiate a playback controller. The application layer will later coordinate queue navigation with the existing PlaybackController.
