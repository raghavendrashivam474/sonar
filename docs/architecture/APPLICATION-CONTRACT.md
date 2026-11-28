# SONAR — Application Layer Contract & Command Taxonomy

**Document Version:** 1.0.0  
**Effective Sprint:** S6.0.2  
**Status:** Approved Specification  

---

## 1. Architectural Scope

The **Application Layer** serves as the central coordination facade between user-facing presentation surfaces (Terminal UI, Flutter Desktop, Flutter Mobile) and core subsystems (Audio Engine, Domain Models, Persistence, Online Providers).

All presentation surfaces interact with SONAR strictly through this contract.

---

## 2. Operations Taxonomy & Implementation Status Matrix

Every operation is explicitly classified by status to prevent premature assumptions:

| Operation | Pattern | Status | Description | Target Sprint |
|---|---|---|---|---|
| `Load(PathBuf)` | Command | **EXISTING (Engine)** | Loads a single audio file and opens CPAL audio sink | S4 |
| `Play` | Command | **EXISTING (Engine)** | Starts or resumes audio rendering | S4 |
| `Pause` | Command | **EXISTING (Engine)** | Pauses audio rendering | S4 |
| `TogglePlayPause` | Command | **EXISTING (Engine)** | Toggles Play/Pause state | S4 |
| `Stop` | Command | **EXISTING (Engine)** | Stops playback, clears buffers, terminates worker | S4 |
| `SetVolume(f32)` | Command | **EXISTING (Engine)** | Adjusts atomic output volume (`0.0..=1.0`) | S4 |
| `VolumeUp(f32)` / `VolumeDown(f32)` | Command | **EXISTING (Engine)** | Incremental volume step | S4 |
| `ToggleMute` | Command | **EXISTING (Engine)** | Toggles mute state | S4 |
| `Shutdown` | Command | **EXISTING (Engine)** | Gracefully terminates workers and audio sink | S4 |
| `GetPlaybackSnapshot` | Query | **EXISTING (Engine)** | Non-blocking snapshot of playback state, timing, and volume | S4 |
| `Seek(Duration)` | Command | **PROPOSED** | Jumps playback position in active stream | S6.1 / S6.2 |
| `EnqueueTrack(Track)` | Command | **PROPOSED** | Adds a track to the playback queue | S6.1 |
| `RemoveFromQueue(usize)` | Command | **PROPOSED** | Removes a track from queue by index | S6.1 |
| `MoveQueueItem(usize, usize)` | Command | **PROPOSED** | Reorders items within the queue | S6.1 |
| `ClearQueue` | Command | **PROPOSED** | Clears upcoming queue items | S6.1 |
| `GetQueueSnapshot` | Query | **PROPOSED** | Retrieves current queue and active track | S6.1 |
| `SearchCatalogue(String)` | Query | **PROPOSED** | Queries local library and online providers | S6.3 / S6.4 |
| `SyncLibrary` | Command | **DEFERRED** | Multi-device playlist and library synchronization | Future (Post-S6) |

---

## 3. Application Event Broadcasting Contract

The Application Layer broadcasts events to registered presentation listeners. Events are informational state notifications:

| Event | Payload | Frequency | Semantics |
|---|---|---|---|
| `PlaybackStateChanged` | `PlaybackStateDto` | State-driven | Emitted on transitions (e.g. Ready -> Playing -> Paused) |
| `TrackChanged` | `Option<TrackDto>` | Event-driven | Emitted when active track begins or changes |
| `PositionUpdated` | `PositionDto` (elapsed, total) | Polled / 10 Hz | Current rendering progress |
| `VolumeChanged` | `VolumeDto` (volume, is_muted) | Event-driven | Emitted on volume or mute alterations |
| `QueueUpdated` | `QueueSnapshotDto` | Event-driven | Emitted on queue insertion, removal, or reordering |
| `PlaybackError` | `PlaybackErrorDto` | Event-driven | Emitted when decoding or audio hardware encounters fatal error |
