**To:** Principal Architect / Senior Rust Systems Engineer  
**From:** Systems & Application Engineering  
**Sprint:** S6.2 — Application Playback Orchestration & Queue Integration  
**Baseline:** `v-0.0.6.1` (Commit `4205d8a`)  
**Target Release:** `v-0.0.6.2`  
**Verification Status:** 135 Rust Tests Passing | 9 Flutter Tests Passing | `cargo clippy -- -D warnings` Clean | `cargo fmt --check` Clean  

---

## 1. Executive Summary

Sprint S6.2 bridged the gap between the pure, technology-agnostic music domain layer introduced in S6.1 (`src/domain/`) and the hardware-backed audio execution engine (`src/playback/controller.rs`). 

Prior to S6.2, SONAR's `PlaybackController` operated as a standalone single-file player with no concept of queue ordering, track identity persistence, or automatic multi-track progression. Meanwhile, the S6.1 `Queue` and `PlaybackContext` existed as pure in-memory domain models disconnected from Symphonia decoding and CPAL audio sinks.

In S6.2, we designed and implemented the **Application Playback Orchestration Layer (`src/application/`)**, centered on `PlaybackCoordinator`. This layer unifies the domain `Queue`, the `PlaybackContext` finite state machine, and the canonical `PlaybackController` within the single `sonar-bridge-coordinator` actor thread. It delivers deterministic non-wrapping track navigation, autonomous track advancement upon audio buffer drain, safe live queue mutation during active playback, and full FFI exposure to Flutter via `flutter_rust_bridge` v2—all while preserving strict zero-allocation, lock-free invariants on the realtime CPAL audio callback thread.

---

## 2. What Was Implemented & How It Works

### 2.1 Application Layer Architecture (`src/application/`)

We created a new top-level module `src/application/` comprising four submodules:

1. **`src/application/errors.rs` (`ApplicationError`)**:
   - Unifies domain validation errors (`DomainError`), queue operation errors (`QueueError`), and playback/decoder engine errors into a single typed hierarchy (`ApplicationError::Queue`, `ApplicationError::Domain`, `ApplicationError::Engine`, `ApplicationError::TrackNotFound`, `ApplicationError::NavigationBoundary`, `ApplicationError::Decoder`).
   - Implements `std::error::Error`, `Display`, and `From` conversions for ergonomic propagation with `?`.

2. **`src/application/snapshot.rs` (`QueueSnapshot`, `QueueEntrySnapshot`)**:
   - Provides immutable, point-in-time value snapshots of the queue state, enriched with resolved `Track` metadata (title, artist, album, duration, `is_current` flag) so consumers (CLI, TUI, and FFI Bridge) never need to query the track registry separately.

3. **`src/application/coordinator.rs` (`PlaybackCoordinator`)**:
   - Acts as the single application-level orchestrator. It owns:
     - `queue: Queue` (S6.1 domain queue managing `QueueEntryId` ordering and active pointer).
     - `context: PlaybackContext` (S6.1 domain finite state machine tracking `Empty`, `Ready`, `Playing`, `Paused`, `Stopped`, `Error`).
     - `controller: PlaybackController` (the single canonical audio execution engine).
     - `tracks: HashMap<TrackId, Track>` (in-memory catalog mapping `TrackId` to `Track` entities and their `TrackSource::LocalFile` paths).

```
Flutter UI / Dart Isolate
       │
       ▼  (Async FFI via flutter_rust_bridge v2)
Bridge API (src/bridge/api.rs)
       │
       ▼  (crossbeam_channel::bounded(64) + 20ms Heartbeat Tick)
BridgeService Actor Thread (`sonar-bridge-coordinator`)
       │
       ▼  (Exclusive Single-Threaded Ownership)
┌─────────────────────────────────────────────────────────────────────────┐
│ PlaybackCoordinator (src/application/coordinator.rs)                    │
│                                                                         │
│  ┌─────────────────────┐  ┌────────────────────┐  ┌──────────────────┐  │
│  │    Domain Queue     │  │   Track Registry   │  │ PlaybackContext  │  │
│  │  (Order & Identity) │  │ HashMap<TrackId,T> │  │  (Domain FSM)    │  │
│  └──────────┬──────────┘  └─────────┬──────────┘  └────────▲─────────┘  │
│             │                       │                      │            │
│             └───────────────────────┼──────────────────────┘            │
│                                     ▼                                   │
│  ┌───────────────────────────────────────────────────────────────────┐  │
│  │ PlaybackController (Single Canonical Audio Engine Authority)      │  │
│  │  • DecoderWorker (Symphonia background thread)                    │  │
│  │  • SpscRingBuffer (Lock-free audio sample transport)              │  │
│  │  • RingBufferMonitor (Atomic sample counters & EOF drain state)   │  │
│  │  • AudioSink (CpalAudioSink in prod / MockAudioSink in tests)     │  │
│  └───────────────────────────────────────────────────────────────────┘  │
└─────────────────────────────────────────────────────────────────────────┘
```

### 2.2 Single Playback Authority & State Synchronization

A core architectural constraint of S6.2 was **never creating a second `PlaybackController` or parallel audio stream**.
- When `BridgeService` initializes its background actor (`sonar-bridge-coordinator`), it constructs a single `PlaybackController` and transfers ownership into `PlaybackCoordinator::new(controller)`.
- Every playback action (`play()`, `play_entry()`, `pause()`, `toggle_play_pause()`, `stop()`, `next()`, `previous()`) executes through `PlaybackCoordinator`.
- Whenever the coordinator instructs `self.controller` to load or transition, it immediately dispatches the corresponding `PlaybackTransitionEvent` (`TrackSelected`, `Play`, `Pause`, `Stop`, `TrackFinished`, `TrackUnloaded`, `Failure`) to `self.context`, keeping the domain FSM and the hardware engine state strictly synchronized.

### 2.3 Autonomous Track Advancement Protocol (`update_lifecycle`)

Audio stream completion occurs asynchronously when the Symphonia `DecoderWorker` hits EOF and the CPAL output callback drains the remaining frames from the `SpscRingBuffer`.
1. Inside `PlaybackController::update_lifecycle()`, the controller inspects `RingBufferMonitor::metrics().is_drained()`. When drained, the controller pauses the hardware sink and sets its internal state to `PlaybackState::Completed`.
2. In `src/bridge/service.rs`, the actor loop wakes up every **20ms** (`recv_timeout(Duration::from_millis(20))`) and invokes `coordinator.update_lifecycle()`.
3. `PlaybackCoordinator::update_lifecycle()` executes the following deterministic logic:
   - First, it calls `self.controller.update_lifecycle()`.
   - Next, it checks if `self.controller.snapshot().state == PlaybackState::Completed`.
   - **If `self.queue.can_advance()` is `true`**:
     - Calls `self.queue.advance()` to move the queue pointer to the next `QueueEntry`.
     - Resolves the `TrackId` from `self.tracks`, loads the file into `self.controller`, starts playback, and transitions `self.context` through `TrackSelected` -> `Play`.
   - **If `self.queue.can_advance()` is `false` (end of queue reached)**:
     - Enforces the **non-wrapping invariant**: it does *not* loop back to index 0.
     - Fires `PlaybackTransitionEvent::TrackFinished` on `self.context` (transitioning the domain FSM to `Stopped`) and calls `self.controller.stop()`.

### 2.4 Deterministic Navigation & Live Queue Mutation Rules

- **Duplicate Track Identity Preservation**: Adding the same `Track` multiple times (`push_track`) registers the `Track` metadata once in `self.tracks` by `TrackId`, while the `Queue` assigns a monotonically unique `QueueEntryId` (`queue-entry-1`, `queue-entry-2`, etc.) to each entry.
- **Non-Wrapping `next()` and `previous()`**:
  - `next()` checks `self.queue.can_advance()`. If at the end of the queue (or empty), it returns `Err(ApplicationError::NavigationBoundary)` without interrupting or mutating current state.
  - `previous()` checks `self.queue.can_retreat()`. If at index 0 (or empty), it returns `Err(ApplicationError::NavigationBoundary)`.
- **Live Removal of Active vs. Inactive Entries (`remove_entry`)**:
  - Before removing an entry from `self.queue`, the coordinator records `was_playing_removed = (self.queue.current_entry().map(|e| &e.id) == Some(entry_id))` and `was_actively_playing = (self.controller.snapshot().state == PlaybackState::Playing)`.
  - If an **inactive** entry is removed (before or after the current track), `self.queue.remove_by_id()` adjusts internal indices while preserving the active `QueueEntryId`, and audio playback continues without a single dropped sample.
  - If the **currently playing** entry is removed:
    - The domain queue automatically shifts its current pointer to the next available entry (or retreats to the new tail if the removed item was last).
    - If a new current entry exists and was at the tail, the coordinator stops active audio and sets the context to `Ready`.
    - If a subsequent entry stepped into the current slot and audio was actively playing, the coordinator immediately loads and plays the new current track.
    - If the queue became completely empty, the coordinator calls `self.controller.stop()` and transitions `self.context` via `PlaybackTransitionEvent::TrackUnloaded` to `PlaybackDomainState::Empty`.
- **Legacy `bridge_load_track` Compatibility**:
  - To preserve backward compatibility with S6.0.3 single-track callers, `BridgeCommand::LoadTrack(path)` inspects the file metadata, constructs a validated domain `Track`, clears the queue, pushes the track, and calls `coordinator.play_entry(&entry_id)`.

### 2.5 FFI Bridge & DTO Expansion (`src/bridge/`)

1. **DTOs (`src/bridge/dto.rs`)**:
   - Added `QueueEntryDto` (`id`, `track_id`, `title`, `artist`, `album`, `duration_seconds`, `is_current`).
   - Added `QueueSnapshotDto` (`entries`, `current_index`, `current_entry_id`, `total_tracks`).
2. **Non-Blocking Telemetry Cache (`src/bridge/service.rs`)**:
   - Alongside `cached_snapshot: Arc<RwLock<PlaybackSnapshotDto>>`, we added `cached_queue: Arc<RwLock<QueueSnapshotDto>>`.
   - Every actor tick and every queue-mutating command updates `cached_queue` so `bridge_get_queue_snapshot()` reads from the `RwLock` in nanoseconds without blocking on the actor channel.
3. **Exported Bridge Functions (`src/bridge/api.rs`)**:
   - `bridge_add_to_queue(path: String) -> Result<QueueEntryDto, String>`
   - `bridge_play_queue_entry(entry_id: String) -> Result<PlaybackSnapshotDto, String>`
   - `bridge_next_track() -> Result<PlaybackSnapshotDto, String>`
   - `bridge_previous_track() -> Result<PlaybackSnapshotDto, String>`
   - `bridge_remove_from_queue(entry_id: String) -> Result<QueueSnapshotDto, String>`
   - `bridge_clear_queue() -> Result<QueueSnapshotDto, String>`
   - `bridge_get_queue_snapshot() -> QueueSnapshotDto`

---

## 3. Engineering Problems Faced & How We Mitigated Them

During implementation and FFI binding generation, we encountered four notable technical hurdles. Below is the root-cause analysis and exact mitigation applied for each.

### Problem 1: `flutter_rust_bridge_codegen` MIR Parser Panic on `PlaybackController`
- **Symptom**: Running `flutter_rust_bridge_codegen generate` panicked inside `frb_codegen` with:
  `thread 'main' panicked at ... no entry found for key=MirStructIdent(NamespacedName { namespace: Namespace { joined_path: "crate::playback::controller" }, name: "PlaybackController" })`
- **Root Cause**: `flutter_rust_bridge` v2 performs static AST/MIR scraping across modules referenced by `src/bridge/`. When it traversed from `src/bridge/` into `crate::application` and `crate::playback`, it attempted to inspect `PlaybackController` as a translatable struct. Because `PlaybackController` contains `sink: Option<Box<dyn AudioSink>>` (a trait object) and internal non-FFI types, FRB's struct mirrored-type resolver failed to register it in its translatable struct map and panicked on lookup. Additionally, helper conversion methods (`from_domain_track`, `from_snapshot`) defined directly inside `impl TrackDto` and `impl PlaybackSnapshotDto` in `src/bridge/dto.rs` caused FRB to pull internal domain and playback types into the FFI scraping graph.
- **Mitigation**:
  1. Annotated both `PlaybackController` (`src/playback/controller.rs`) and `PlaybackCoordinator` (`src/application/coordinator.rs`) with `#[cfg_attr(feature = "flutter", flutter_rust_bridge::frb(opaque))]`. This explicitly instructs FRB's parser to treat them as opaque handles rather than attempting to destructure their internal fields across the FFI boundary.
  2. Marked internal DTO conversion helpers in `src/bridge/dto.rs` (`TrackDto::from_metadata`, `TrackDto::from_domain_track`, `PlaybackSnapshotDto::from_snapshot`, `VisualizerFrameDto::from_frame`) with `#[cfg_attr(feature = "flutter", flutter_rust_bridge::frb(ignore))]` so FRB only generates Dart bindings for the pure data fields and the top-level functions in `src/bridge/api.rs`.

### Problem 2: `flutter_rust_bridge_codegen` Multi-Document YAML Deserialization Failure
- **Symptom**: Codegen initially failed before parsing Rust files with:
  `Error: deserializing from YAML containing more than one document is not supported`
- **Root Cause**: Inspecting the raw hex bytes of all `.yaml` and `.yml` files in the workspace revealed a 3-byte UTF-8 Byte Order Mark (`0xEF 0xBB 0xBF`) at the beginning of `apps/flutter/pubspec.yaml` and `.github/workflows/ci.yml`. `serde_yaml` (used internally by `flutter_rust_bridge_codegen`) treats a leading BOM followed by YAML content as an implicit document boundary, triggering a multi-document rejection error.
- **Mitigation**: Wrote a byte-level inspection and stripping pass across all YAML configuration files (`flutter_rust_bridge.yaml`, `apps/flutter/pubspec.yaml`, `.github/workflows/ci.yml`), removing the `0xEF 0xBB 0xBF` prefix and saving strictly as UTF-8 without BOM. Codegen immediately proceeded past configuration loading.

### Problem 3: Control Character Injection (`0x0C` Form Feed & `0x09` Tab) in Doc Comments
- **Symptom**: Running `cargo clippy --all-targets --all-features -- -D warnings` failed on line 112 of `src/application/coordinator.rs`:
  `error: using tabs in doc comments is not recommended ... /// Reorders an entry from ␌rom_index to     o_index.`
- **Root Cause**: When generating the doc comment `"/// Reorders an entry from `from_index` to `to_index`."` inside a double-quoted PowerShell string, PowerShell interpreted the backtick `` ` `` as its escape character: `` `f `` became ASCII `0x0C` (Form Feed) and `` `t `` became ASCII `0x09` (Horizontal Tab).
- **Mitigation**: Inspected the exact character code array of line 112 (`12:\f` and `9:\t`), and surgically replaced the line using a single-quoted literal string (`'/// Reorders an entry from `from_index` to `to_index`.'`) with `[System.IO.File]::WriteAllLines`, verifying the resulting ASCII byte sequence (`96:` `102:f` ... `96:` `116:t`).

### Problem 4: Strict Clippy Lint Compliance Under `-D warnings`
- **Symptom**: Two additional Clippy errors surfaced under `--all-targets --all-features -- -D warnings`:
  1. `error: method next can be confused for the standard trait method std::iter::Iterator::next` in `src/application/coordinator.rs`.
  2. `error: items after a test module` (`clippy::items_after_test_module`) in `src/bridge/service.rs` where `fn map_queue_snapshot` was placed at the bottom of the file below `#[cfg(test)] mod tests`.
- **Mitigation**:
  1. Added `#[allow(clippy::should_implement_trait)]` above `PlaybackCoordinator::next(&mut self)` because `next()` and `previous()` are the established domain vocabulary for transport navigation, not an iterator implementation.
  2. Relocated `fn map_queue_snapshot` above `#[cfg(test)] mod tests` in `src/bridge/service.rs`.

---

## 4. Realtime Audio Safety & Invariant Audit

A critical gate for S6.2 was ensuring that adding queue orchestration and autonomous track advancement did not compromise the realtime audio callback invariants established in S6.0.2:

| Realtime Invariant | Status in S6.2 | Architectural Mechanism |
|---|---|---|
| **Zero Heap Allocations in Audio Callback** | **Verified** | `src/output/stream.rs` (`render_f32`, `render_i16_chunked`, `render_u16_chunked`) was not modified. Queue state lives strictly in `PlaybackCoordinator` on the actor thread. |
| **Zero Blocking Locks in Audio Callback** | **Verified** | Audio callback only reads from `SpscRingBufferConsumer` and atomic `SharedAudioControls`. It never touches `Queue`, `PlaybackContext`, or `RwLock<QueueSnapshotDto>`. |
| **Zero File I/O or Syscalls in Audio Callback** | **Verified** | When `update_lifecycle()` detects `PlaybackState::Completed`, file opening and Symphonia probing for the next track happen on the `sonar-bridge-coordinator` actor thread and `sonar-decoder-worker` thread. |
| **Single PlaybackController Authority** | **Verified** | `PlaybackCoordinator` takes ownership of the sole `PlaybackController` instance. Track transitions reuse the controller via `controller.load()` / `controller.load_custom()`, tearing down the prior sink/decoder worker cleanly before starting the next. |

---

## 5. Verification & Test Suite Breakdown

### 5.1 Hardware-Independent Integration Suite (`tests/application_orchestration_tests.rs`)
To test orchestration deterministically on headless CI servers without physical sound cards, we exposed `PlaybackCoordinator::load_custom_entry(&mut self, entry_id: &QueueEntryId, decoder: Box<dyn AudioDecoder>, sink: Box<dyn AudioSink>)` and built 5 comprehensive integration tests using `MockAudioSink` and a synthetic `DummyDecoder`:

1. **`test_orchestration_queue_population_and_duplicate_identity`**:
   - Pushes duplicate tracks (`trk-01` twice, `trk-02` once), verifies 3 distinct `QueueEntryId`s are generated, and validates `QueueSnapshot` metadata resolution.
2. **`test_orchestration_custom_load_and_playback_transitions`**:
   - Exercises the full transport state machine (`Empty` -> `Ready` -> `Playing` -> `Paused` -> `Playing` -> `Stopped`) and asserts 1:1 state parity between `PlaybackController::snapshot().state` and `PlaybackContext::state()`.
3. **`test_orchestration_remove_active_entry_and_clear_queue`**:
   - Removes the actively playing entry, verifying the coordinator advances the queue pointer to the next entry, and verifies `clear_queue()` stops the engine and resets the domain context to `Empty`.
4. **`test_orchestration_navigation_boundaries_no_wraparound`**:
   - Verifies calling `previous()` at index 0 returns `Err(ApplicationError::NavigationBoundary)` and calling `next()` at the tail returns `Err(ApplicationError::NavigationBoundary)` without wrapping around.
5. **`test_orchestration_automatic_advancement_on_stream_drain`**:
   - Loads a short 10-frame synthetic stream, starts playback, lets the decoder hit EOF and drain, and invokes `coordinator.update_lifecycle()`. Verifies the coordinator detects `PlaybackState::Completed`, automatically advances the queue to entry 2, and when the final track drains, transitions cleanly to `Stopped` without wrapping.

### 5.2 Aggregate Test Results
- **Rust Test Suite (`cargo test --all-targets --all-features`)**: **135 passed, 0 failed**
  - `src/lib.rs` unit tests: 110 passed (includes 3 new unit tests in `application::coordinator::tests` and 1 new test in `bridge::service::tests::test_bridge_service_queue_snapshot_empty_initially`).
  - `src/main.rs` binary test: 1 passed.
  - `tests/application_orchestration_tests.rs`: 5 passed.
  - `tests/decoder_tests.rs`: 12 passed.
  - `tests/diagnostics_tests.rs`: 3 passed.
  - `tests/domain_queue_integration_tests.rs`: 1 passed.
  - `tests/playback_tests.rs`: 3 passed.
- **Flutter Test Suite (`flutter test` in `apps/flutter/`)**: **9 passed, 0 failed**
  - `test/bridge_contract_test.dart`: 8 passed (expanded with `QueueEntryDto` and `QueueSnapshotDto` contract verification tests).
  - `test/bridge_smoke_test.dart`: 1 passed.

---

## 6. Inventory of Repository Changes

| File Path | Change Type | Summary of Changes |
|---|---|---|
| `src/application/mod.rs` | **New** | Declares `coordinator`, `errors`, and `snapshot` submodules and re-exports public types. |
| `src/application/errors.rs` | **New** | Defines `ApplicationError` enum wrapping `QueueError`, `DomainError`, engine, decoder, and boundary errors. |
| `src/application/snapshot.rs` | **New** | Defines `QueueEntrySnapshot` and `QueueSnapshot` value types. |
| `src/application/coordinator.rs` | **New** | Implements `PlaybackCoordinator` uniting `Queue`, `PlaybackContext`, `Track` registry, and `PlaybackController`. |
| `src/lib.rs` | **Modified** | Registers `pub mod application;` and updates `SPRINT_ID` banner constant. |
| `src/playback/controller.rs` | **Modified** | Adds `#[cfg_attr(feature = "flutter", flutter_rust_bridge::frb(opaque))]` to `PlaybackController`. |
| `src/bridge/dto.rs` | **Modified** | Adds `QueueEntryDto` and `QueueSnapshotDto`; marks internal Rust conversion helpers with `#[frb(ignore)]`. |
| `src/bridge/service.rs` | **Modified** | Replaces raw `PlaybackController` ownership in actor loop with `PlaybackCoordinator`; adds queue commands and `cached_queue` snapshot `RwLock`. |
| `src/bridge/api.rs` | **Modified** | Exposes `bridge_add_to_queue`, `bridge_play_queue_entry`, `bridge_next_track`, `bridge_previous_track`, `bridge_remove_from_queue`, `bridge_clear_queue`, and `bridge_get_queue_snapshot`. |
| `src/bridge/mod.rs` | **Modified** | Re-exports updated bridge API and DTO surface. |
| `src/frb_generated.rs` | **Modified** | Regenerated Rust FFI glue via `flutter_rust_bridge_codegen` v2.7.1. |
| `apps/flutter/lib/src/rust/...` | **Modified** | Regenerated Dart FFI bindings (`api.dart`, `dto.dart`, `frb_generated.dart`). |
| `apps/flutter/test/bridge_contract_test.dart` | **Modified** | Added Dart unit tests verifying `QueueEntryDto` and `QueueSnapshotDto` serialization contracts. |
| `tests/application_orchestration_tests.rs` | **New** | 5 end-to-end hardware-independent integration tests for S6.2 orchestration. |
| `docs/development/s6/s6.2/*` | **New** | Complete S6.2 engineering documentation (`00` through `06`). |

---

## 7. Readiness for S6.3

With `PlaybackCoordinator` managing queue state and autonomous track transitions behind the FFI bridge, the Flutter frontend now has all required primitives (`bridgeAddToQueue`, `bridgePlayQueueEntry`, `bridgeNextTrack`, `bridgePreviousTrack`, `bridgeRemoveFromQueue`, `bridgeClearQueue`, `bridgeGetQueueSnapshot`) to build the interactive Queue Drawer, Track List, and Transport Next/Previous UI controls in Sprint S6.3 without writing any playback state-machine logic in Dart.