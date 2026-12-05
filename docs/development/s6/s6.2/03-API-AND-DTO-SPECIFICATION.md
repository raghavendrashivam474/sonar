# SONAR S6.2 — Stage 2: API & DTO Specification

## 1. Application Layer Public Contracts

### 1.1 `PlaybackCoordinator` (`src/application/coordinator.rs`)
```rust
impl PlaybackCoordinator {
    pub fn new(controller: PlaybackController) -> Self;
    pub fn with_default_controller(initial_volume: f32) -> Result<Self, ApplicationError>;

    // Queue Mutation
    pub fn push_track(&mut self, track: Track) -> QueueEntryId;
    pub fn extend_tracks(&mut self, tracks: Vec<Track>) -> Vec<QueueEntryId>;
    pub fn insert_track(&mut self, index: usize, track: Track) -> Result<QueueEntryId, ApplicationError>;
    pub fn remove_entry(&mut self, entry_id: &QueueEntryId) -> Result<(), ApplicationError>;
    pub fn move_entry(&mut self, from_index: usize, to_index: usize) -> Result<(), ApplicationError>;
    pub fn clear_queue(&mut self);

    // Playback Controls
    pub fn play(&mut self) -> Result<(), ApplicationError>;
    pub fn play_entry(&mut self, entry_id: &QueueEntryId) -> Result<(), ApplicationError>;
    pub fn pause(&mut self) -> Result<(), ApplicationError>;
    pub fn toggle_play_pause(&mut self) -> Result<(), ApplicationError>;
    pub fn stop(&mut self);
    pub fn next(&mut self) -> Result<(), ApplicationError>;
    pub fn previous(&mut self) -> Result<(), ApplicationError>;

    // Lifecycle & Testing Hooks
    pub fn update_lifecycle(&mut self) -> Result<(), ApplicationError>;
    pub fn load_custom_entry(&mut self, entry_id: &QueueEntryId, decoder: Box<dyn AudioDecoder>, sink: Box<dyn AudioSink>) -> Result<(), ApplicationError>;

    // Telemetry & State Inspection
    pub fn queue_snapshot(&self) -> QueueSnapshot;
    pub fn playback_snapshot(&self) -> PlaybackSnapshot;
    pub fn playback_context(&self) -> &PlaybackContext;
    pub fn current_track(&self) -> Option<&Track>;
}
```

### 1.2 `ApplicationError` (`src/application/errors.rs`)
```rust
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ApplicationError {
    Queue(QueueError),
    Domain(DomainError),
    Engine(String),
    TrackNotFound(String),
    NavigationBoundary(String),
    Decoder(String),
}
```

---

## 2. Cross-Language Bridge DTOs (`src/bridge/dto.rs`)

### 2.1 `QueueEntryDto`
```rust
#[derive(Debug, Clone, PartialEq)]
pub struct QueueEntryDto {
    pub id: String,
    pub track_id: String,
    pub title: String,
    pub artist: String,
    pub album: Option<String>,
    pub duration_seconds: f64,
    pub is_current: bool,
}
```

### 2.2 `QueueSnapshotDto`
```rust
#[derive(Debug, Clone, PartialEq)]
pub struct QueueSnapshotDto {
    pub entries: Vec<QueueEntryDto>,
    pub current_index: Option<usize>,
    pub current_entry_id: Option<String>,
    pub total_tracks: usize,
}
```

---

## 3. Bridge Exported API (`src/bridge/api.rs`)

These functions are bound via `flutter_rust_bridge` v2 and compiled into native C-ABI symbols:

| Bridge Function | Arguments | Return Type | Description |
| :--- | :--- | :--- | :--- |
| `bridge_add_to_queue` | `path: String` | `Result<QueueEntryDto, String>` | Inspects file, constructs `Track`, appends to coordinator queue. |
| `bridge_play_queue_entry` | `entry_id: String` | `Result<PlaybackSnapshotDto, String>` | Plays specific entry by ID, updating engine and domain context. |
| `bridge_next_track` | `None` | `Result<PlaybackSnapshotDto, String>` | Non-wrapping advance to next queue item. |
| `bridge_previous_track` | `None` | `Result<PlaybackSnapshotDto, String>` | Non-wrapping retreat to previous queue item. |
| `bridge_remove_from_queue` | `entry_id: String` | `Result<QueueSnapshotDto, String>` | Removes entry; safely switches track if currently playing. |
| `bridge_clear_queue` | `None` | `Result<QueueSnapshotDto, String>` | Stops engine, resets domain context, purges queue. |
| `bridge_get_queue_snapshot` | `None` | `QueueSnapshotDto` | Non-blocking snapshot of full queue state. |

---

## 4. Flutter Dart Bindings (`apps/flutter/lib/src/rust/bridge/`)

Generated automatically by `flutter_rust_bridge_codegen`:

```dart
Future<QueueEntryDto> bridgeAddToQueue({required String path});
Future<PlaybackSnapshotDto> bridgePlayQueueEntry({required String entryId});
Future<PlaybackSnapshotDto> bridgeNextTrack();
Future<PlaybackSnapshotDto> bridgePreviousTrack();
Future<QueueSnapshotDto> bridgeRemoveFromQueue({required String entryId});
Future<QueueSnapshotDto> bridgeClearQueue();
Future<QueueSnapshotDto> bridgeGetQueueSnapshot();
```