# SONAR — S6.1 Inherited Repository State Audit

**Sprint:** S6.1 — Domain Models & Queue Foundation  
**Starting Branch:** `main` (`sprint/s6.1-domain-models-queue` created from `main`)  
**Starting Release Tag:** `v-0.0.6.0.3`  
**Starting Commit:** `15c0e3c24d4b5f6681ed58f335e723ea7ab9bf6b` (`15c0e3c`)  
**Audit Status:** Complete — Baseline Verified  

---

## 1. Baseline Quality Gate Verification

All mandatory Rust quality gates were executed prior to any code changes:

| Gate Command | Result | Details |
|---|---|---|
| `cargo fmt --all -- --check` | **PASS** | 0 formatting diffs |
| `cargo clippy --all-targets --all-features -- -D warnings` | **PASS** | 0 warnings, 0 errors |
| `cargo test --all-targets --all-features` | **PASS** | **94 passed**, 0 failed (`75` lib + `1` bin + `12` decoder + `3` diagnostics + `3` playback) |
| `cargo test --lib --no-default-features` | **PASS** | **57 passed**, 0 failed (headless library core) |

---

## 2. Classification of Existing Modules & Structures

### 2.1 Existing and Reusable
- **Playback Engine & Controller (`src/playback/controller.rs`, `src/playback/command.rs`, `src/playback/worker.rs`)**:
  - `PlaybackController` is the canonical single playback authority. It manages `DecoderWorker`, `AudioSink`, `RingBufferMonitor`, and `SharedAudioControls`.
  - **S6.1 Rule:** Must remain the sole playback authority. No second playback controller or audio sink will be created.
- **Engine Playback Lifecycle State (`src/playback/state.rs`)**:
  - `PlaybackState` defines `Empty`, `Loading`, `Ready`, `Playing`, `Paused`, `Stopped`, `Completed`, and `Error(String)`.
  - `PlaybackSnapshot` captures point-in-time metrics (`state`, `metadata`, `elapsed`, `total_duration`, `volume`, `is_muted`, `device_name`, `underruns`).
- **Low-Level Decoder File Metadata (`src/decoder/metadata.rs`)**:
  - `AudioFileMetadata`, `AudioTags` (`title`, `artist`, `album`), `TrackInfo` (`codec`, `sample_rate`, `channels`, `bit_depth`, `channel_layout`), `ContainerType`, `CodecType`.
  - Represents physical file probe output from Symphonia.
- **Bridge Coordinator & DTO Boundary (`src/bridge/service.rs`, `src/bridge/dto.rs`, `src/bridge/api.rs`)**:
  - `BridgeService` owns the single `PlaybackController` on a dedicated actor thread (`sonar-bridge-coordinator`).
  - `TrackDto`, `PlaybackSnapshotDto`, `VisualizerFrameDto`, `PlaybackErrorDto` provide FFI-safe serialized DTOs.
- **Error Handling Pattern (`src/decoder/error.rs`, `src/output/error.rs`)**:
  - Pure `std` enums deriving `Debug, Clone, PartialEq, Eq` with manual `std::fmt::Display` and `std::error::Error` implementations (zero third-party error macro crates).

### 2.2 Existing but Requiring Extension / Formalization
- **Playback State Domain Semantics**:
  - `crate::playback::PlaybackState` captures engine states, including hardware/worker states (`Loading`, `Completed`, `Error`).
  - We need a formal domain-level playback state & transition contract (`src/domain/playback.rs`) that validates legal state transitions, defines how active track/queue identity relates to playback state, and maps deterministically to/from `crate::playback::PlaybackState` without duplicating `PlaybackController`.
- **Metadata to Domain Entity Mapping**:
  - `AudioFileMetadata` in `src/decoder/metadata.rs` and `TrackDto` in `src/bridge/dto.rs` currently bridge directly from decoder output without an intermediate domain entity model (`Track`, `Artist`, `Album`, `TrackSource`).
  - Non-intrusive conversion adapters will allow constructing domain `Track` (and associated `Artist`/`Album` models) from `AudioFileMetadata` while preserving existing `PlaybackController` and `BridgeService` signatures.

### 2.3 Missing (To Be Built in S6.1)
- **Dedicated Domain Module (`src/domain/`)**:
  - Strongly typed domain identifiers (`TrackId`, `ArtistId`, `AlbumId`, `PlaylistId`, `QueueEntryId`) with deterministic validation.
  - Typed domain error hierarchy (`DomainError`, `ValidationError`, `QueueError`, `PlaybackDomainError`).
  - Core music entities (`Track`, `TrackSource`, `Artist`, `Album`, `Playlist`) with invariant enforcement.
  - Deterministic, hardware-independent `Queue` and `QueueEntry` foundation supporting insertion, removal, reordering, current-entry tracking, and next/previous navigation.

### 2.4 Unclear / Architectural Review Items
- **None requiring breaking ADR changes.** All S6.1 requirements align cleanly with `COMPONENT-BOUNDARIES.md` (Section 2.1 Domain Layer) and `DEPENDENCY-RULES.md` (Section 1 Permitted Dependency Flow). No protected subsystem requires invasive refactoring.

---

## 3. Architectural Constraints Relevant to S6.1

1. **Zero Infrastructure/Hardware Coupling in `src/domain/`**:
   - Must compile using only Rust `std` (no `cpal`, `symphonia`, `flutter_rust_bridge`, `ratatui`, `crossterm`, filesystem I/O, or database dependencies).
   - Must compile and pass all tests under `--no-default-features`.
2. **Dependency Direction**:
   - `src/domain/` is a foundational layer. It must not import `cli`, `tui`, `bridge`, `output`, `pipeline`, or `audio`.
3. **Single Playback Authority**:
   - `Queue` manages ordered `QueueEntry` state and navigation pointers (`current_entry`). It never opens files, spawns threads, or controls audio sinks.
4. **Real-Time Audio Callback Safety**:
   - `src/output/` and `src/pipeline/` remain untouched. Zero domain objects enter the real-time CPAL render callback.

---

## 4. Proposed Implementation Locations

```text
src/
├── domain/
│   ├── mod.rs           # Public domain surface and module re-exports
│   ├── identifiers.rs   # TrackId, ArtistId, AlbumId, PlaylistId, QueueEntryId
│   ├── errors.rs        # DomainError, ValidationError, QueueError, PlaybackDomainError
│   ├── track.rs         # Track, TrackSource, TrackBuilder / metadata conversion
│   ├── artist.rs        # Artist entity & validation
│   ├── album.rs         # Album entity & validation
│   ├── playlist.rs      # Playlist entity & deterministic track reference ordering
│   ├── playback.rs      # PlaybackDomainState, PlaybackTransitionEvent, transition rules
│   └── queue/
│       ├── mod.rs       # Queue subsystem exports
│       ├── model.rs     # Queue, QueueEntry, RepeatMode / navigation policies
│       ├── operations.rs# Insertion, removal, reordering, navigation implementation
│       └── tests.rs     # Comprehensive unit & boundary test suite
```