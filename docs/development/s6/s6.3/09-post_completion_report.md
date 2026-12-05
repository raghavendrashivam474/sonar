# Post-Completion Engineering Report: Sprint S6.3 — Audio Library & Metadata Foundation

**To:** Principal Architect / Senior Rust Systems Engineer  
**From:** Systems & Application Engineering  
**Sprint:** S6.3 — Audio Library & Metadata Foundation  
**Branch:** `feature/s6.3-audio-library-metadata`  
**Starting Baseline:** `v-0.0.6.2` (Commit `de4be5c`)  
**Target Release:** `v-0.0.6.3`  
**Verification Status:** 199 Rust Tests Passing | 14 Flutter Tests Passing | `cargo clippy --all-targets --all-features -- -D warnings` Clean | `cargo fmt --check` Clean | `flutter analyze` Clean  

---

## 1. Executive Summary

Prior to Sprint S6.3, SONAR possessed a hardened real-time audio engine (`src/audio/`, `src/decoder/`, `src/pipeline/`, `src/output/`, `src/playback/`), a pure music domain model (`src/domain/`), and an application playback coordinator (`src/application/coordinator.rs`) capable of queued playback and autonomous track advancement. However, track loading was strictly ad-hoc (requiring manual single-file paths), with no mechanism to discover local directories, extract structured container metadata at scale, index relationships between tracks, albums, and artists, or browse and search a local music collection from the Flutter desktop interface.

In Sprint S6.3, we designed and implemented the **Local Audio Library & Metadata Foundation** end-to-end across Rust and Flutter. This encompasses:
1. **Resilient Filesystem Discovery (`src/library/discovery.rs`)** with canonical path normalization and symlink deduplication.
2. **Container Metadata Extraction (`src/library/metadata.rs` & `src/decoder/format.rs`)** using Symphonia container probing without decoding PCM audio frames.
3. **Domain Entity Construction (`src/domain/`)** mapping raw file/tag metadata into validated `Track`, `Album`, and `Artist` domain entities with deterministic identities.
4. **Relational In-Memory Library Index (`src/library/index.rs`)** supporting atomic directory reconciliation, cascading orphan cleanup, and deterministic tie-breaking search.
5. **Application Library Service (`src/application/library.rs`)** providing thread-safe scan orchestration, non-blocking read queries, and direct handoff to `PlaybackCoordinator`.
6. **Flutter Rust Bridge v2 API & Desktop UI (`src/bridge/`, `apps/flutter/`)** delivering a complete desktop library view with directory scanning, tabbed browsing (Tracks, Albums, Artists), live search, and single-click track/album playback and queueing.

All S1–S6.2 architectural invariants remain strictly intact: `PlaybackController` remains the sole audio execution authority, `PlaybackCoordinator` remains the sole queue orchestration authority, the real-time CPAL audio callback remains 100% lock-free and allocation-free, and zero raw PCM samples cross the FFI boundary.

---

## 2. What Was Implemented & How It Works

### 2.1 Filesystem Audio Discovery (`src/library/discovery.rs`)
We implemented a standalone, presentation-independent recursive directory scanner (`discover_audio_files`):
- **Supported Format Filtering:** Matches candidate files case-insensitively by extension against SONAR's verified Symphonia codec support: `.wav`, `.flac`, `.mp3`, and `.ogg` (`SupportedAudioFormat`).
- **Two-Stage Traversal & Symlink Safety:** Uses an iterative breadth-first/depth-first directory stack rather than unbounded recursion. It resolves paths via `fs::canonicalize` to detect and deduplicate symlinked files and prevent infinite symlink directory cycles.
- **Cross-Platform Path Normalization (`NormalizedPath`):** Normalizes canonical paths by stripping Windows verbatim prefixes (`\\?\UNC\` $\rightarrow$ `//`, `\\?\` $\rightarrow$ standard drive path), converting all backslashes (`\`) to forward slashes (`/`), and normalizing Windows drive letters to uppercase. This guarantees that the same physical file produces an identical canonical string across repeated scans.
- **Fault Isolation (`DiscoveryIssue`):** Inaccessible subdirectories, permission errors, or broken symlinks are captured as structured `DiscoveryIssue` records inside `DiscoveryResult` rather than aborting the entire directory scan.

### 2.2 Container Metadata Extraction & Tag Parsing (`src/library/metadata.rs`, `src/decoder/format.rs`)
To extract metadata rapidly without decoding audio frames:
- **Header-Only Probing:** `extract_file_metadata(&DiscoveredAudioFile)` delegates to `crate::decoder::inspect_file`, which probes container headers and metadata revisions (ID3v2, Vorbis comments, RIFF INFO, FLAC metadata blocks) and immediately drops the format reader before any packet decoding occurs.
- **Hardened Tag Normalization:** Extended `src/decoder/format.rs` with strict parsers for common real-world tag formats:
  - **Numeric Tags (`parse_tag_number`):** Handles both plain integers (`"3"`) and slash-delimited totals (`"03/12"` $\rightarrow$ `3`), rejecting zero or malformed strings.
  - **Date Precedence & Parsing (`parse_tag_date`):** Evaluates standard Symphonia `Date` and `ReleaseDate` tags as well as raw fallback keys (`YEAR`, `TYER`, `TDAT`, `TDRC`, `ORIGINALDATE`), extracting valid 4-digit years (`1000..=9999`) from ISO-8601 timestamps (`"2024-05-14T..."`) while preserving raw strings if unparseable.
  - **Role Separation:** Explicitly separates `artist` (`StandardTagKey::Artist`) from `album_artist` (`StandardTagKey::AlbumArtist`) and extracts `disc_number` (`StandardTagKey::DiscNumber`).

### 2.3 Domain Integration & Identity Strategy (`src/domain/`)
We connected `ExtractedFileMetadata` to `src/domain/track.rs`, `src/domain/album.rs`, and `src/domain/artist.rs`:
- **Location-Based Track Identity:** `TrackId` is derived deterministically from the file's `NormalizedPath`, while `Track.file_path` retains the OS-playable `PathBuf`. Title falls back to the file stem if the container title tag is missing or whitespace-only.
- **Artist Construction & Deduplication:** `Artist::from_extracted` constructs validated `Artist` entities from non-empty `artist` and `album_artist` tags. Deterministic `ArtistId`s are derived from case-folded, whitespace-trimmed artist names (`artist:<normalized_name>`).
- **Collision-Resistant Album Identity:** `Album::from_extracted` constructs an `Album` only when a non-blank album title tag exists (never fabricating synthetic `"Unknown Album"` entities). To prevent collisions when two different artists release albums with the same title (e.g., `"Greatest Hits"`), `Album::derive_id` incorporates both the normalized album title and the primary artist identity (`album:<title>::<artist>`).

### 2.4 Relational In-Memory Library Index (`src/library/index.rs`)
We implemented `LibraryIndex` as a deterministic, BTree-backed relational store maintaining strict referential integrity:
- **Primary & Secondary Indexes:** Stores `Track`, `Album`, and `Artist` records in `BTreeMap` collections alongside secondary lookup tables (`album_tracks`, `artist_tracks`, `artist_albums`) and provenance tracking (`TrackOrigin` mapping discovered root paths and symlinks to canonical `TrackId`s).
- **Atomic Scoped Reconciliation (`reconcile`):**
  - **Upsert & Scalar Replacement:** Adds newly discovered tracks and updates metadata for existing tracks. If a track's artist or album tags change between scans, old secondary associations are cleanly detached and replaced.
  - **Scoped Deletion Protection:** Tracks belonging to the scanned root that are no longer present on disk are removed *only* if their parent directory was not flagged as an inaccessible subtree during discovery and the file did not simply fail transient extraction.
  - **Cascading Cleanup:** Automatically prunes `Album` and `Artist` entities whose last referencing track has been removed or updated away.
- **Deterministic Search & Tie-Breaking:** `search(&str)` performs case-insensitive substring matching across tracks (title, artist, album), albums (title, artist), and artists (name), sorting results deterministically by primary display fields and canonical IDs.
- **Invariant Self-Verification (`verify_invariants`):** Validates bidirectional consistency across all primary maps and secondary relation sets.

### 2.5 Application Library Service & Playback Handoff (`src/application/library.rs`)
We introduced `LibraryService` in the application layer to coordinate between `LibraryIndex` and `PlaybackCoordinator`:
- **Concurrency Model:** Wraps `LibraryIndex` in an `Arc<RwLock<LibraryIndex>>`. During `scan_directory`, all slow disk I/O (directory traversal and Symphonia file probing) executes **outside** the `RwLock`. The write lock is acquired only briefly at the end for the in-memory `reconcile` step. Concurrent UI queries (`snapshot`, `tracks`, `albums`, `artists`, `search`) acquire non-blocking read locks.
- **Coordinator Handoff:**
  - `play_track(&TrackId, &mut PlaybackCoordinator)` resolves the `Track` from the read-locked index, appends it to the coordinator queue, and immediately starts playback via `coordinator.play_queue_entry()`.
  - `play_album(&AlbumId, &mut PlaybackCoordinator)` resolves all tracks belonging to the album in canonical disc/track order, clears the current queue, loads all album tracks, and starts playback from the first track.
  - `add_track_to_queue` and `add_album_to_queue` append tracks to the active queue without interrupting ongoing playback.

### 2.6 Cross-Language Bridge & FRB v2 Codegen (`src/bridge/`, `apps/flutter/lib/src/rust/`)
- **Bridge DTOs (`src/bridge/dto.rs`):** Defined FFI-safe value types: `BridgeTrackRecord`, `BridgeAlbumRecord`, `BridgeArtistRecord`, `BridgeLibrarySnapshot`, `BridgeLibraryScanSummary`, and `BridgeSearchResults`.
- **Service & API (`src/bridge/service.rs`, `src/bridge/api.rs`):** Integrated `LibraryService` into `BridgeService`. Read-only library queries and directory scans execute directly against `LibraryService` without blocking the 20ms `sonar-bridge-coordinator` playback actor loop, while playback handoff commands (`PlayLibraryTrack`, `PlayLibraryAlbum`, `AddLibraryTrackToQueue`, `AddLibraryAlbumToQueue`) dispatch through the coordinator channel to preserve single-threaded ownership of `PlaybackCoordinator`.
- **FRB Codegen:** Regenerated Rust and Dart bindings via `flutter_rust_bridge_codegen generate`.

### 2.7 Flutter Desktop Library Experience (`apps/flutter/`)
- **`LibraryController` (`lib/src/services/library_controller.dart`):** A `ValueNotifier<LibraryState>` service managing directory path selection, asynchronous scan execution, live search querying, tab switching (`LibraryTab.tracks`, `albums`, `artists`), and playback/queue handoff coupled with `AudioController.refreshSnapshot()`.
- **`LibraryWidget` (`lib/src/widgets/library_widget.dart`):** Integrated into the main desktop split layout (`lib/main.dart`), featuring:
  - Directory input bar and **Scan Folder** action button with loading state.
  - Dismissible scan telemetry banner (displaying discovered/extracted counts, added/updated/removed deltas, and scan duration in ms) and error banner.
  - Segmented tab navigation (**Tracks**, **Albums**, **Artists**) with live entity badges and a real-time backend search bar.
  - Track rows with play-now and add-to-queue actions, formatted durations, and Album cards with one-click full-album playback and queueing.

---

## 3. Problems Faced & How We Mitigated Them

### Problem 1: Real-World Container Tag Messiness & Missing Metadata
- **Issue:** Container tags across WAV, FLAC, MP3, and OGG files frequently store track numbers as `"04/12"`, dates in varied ISO or raw year tags (`TYER`, `TDRC`, `YEAR`), or omit `Title` and `AlbumArtist` altogether. Naive parsing either panics, drops valid numbers, or conflates track artists with album artists.
- **Mitigation:** We built dedicated parser routines (`parse_tag_number`, `parse_tag_date`) in `src/decoder/format.rs` with explicit precedence rules and raw-tag fallbacks. In `src/domain/`, we enforced strict rules: missing track titles fall back to the filename stem, missing `AlbumArtist` falls back to track `Artist` for album attribution without overwriting the track's own artist list, and missing `Album` tags result in `album_id: None` rather than polluting the index with fake `"Unknown Album"` records.

### Problem 2: Album Title Collisions Across Different Artists
- **Issue:** Deriving `AlbumId` solely from the album title caused tracks from different artists with identically named albums (e.g., `"Live"`, `"Greatest Hits"`) to merge into a single corrupted `Album` entity.
- **Mitigation:** We designed `Album::derive_id(title, artist_Fallback)` to hash/format both the normalized album title and the normalized primary artist name (`album:<normalized_title>::<normalized_artist>`), verified by dedicated unit and integration collision tests (`test_album_identical_titles_different_artists_collision_avoidance`).

### Problem 3: Windows Verbatim Path Prefixes (`\\?\`) & Cross-Platform Identity Drift
- **Issue:** On Windows, `std::fs::canonicalize` prepends verbatim prefixes (`\\?\C:\...` or `\\?\UNC\server\share`) and uses backslash separators. When comparing paths or converting to string IDs, minor differences in path representation caused duplicate track identities or failed assertions against standard paths.
- **Mitigation:** We implemented `normalize_canonical_path` in `src/library/discovery.rs` to strip `\\?\UNC\` and `\\?\`, uppercase Windows drive letters, and convert all path separators to forward slashes (`/`), while keeping the original `PathBuf` in `Track.file_path` so OS file open calls in Symphonia work natively.

### Problem 4: False Track Deletions During Partial / Permission-Denied Rescans
- **Issue:** During directory reconciliation, any previously indexed track under the scanned root that is not seen in the new scan is normally considered deleted from disk. However, if a subdirectory temporarily becomes unreadable (permission denied) or a file experiences a transient I/O failure during metadata probing, naive reconciliation would falsely wipe those tracks and their albums from the library.
- **Mitigation:** In `LibraryIndex::reconcile`, we inspect `DiscoveryResult.issues` and `ExtractionFailure` paths. Any existing track residing under an inaccessible directory prefix or matching a transient extraction failure path is explicitly protected from removal during reconciliation (`test_inaccessible_subtree_and_partial_scan_protection` and `test_reconciliation_extraction_failure_safety`).

### Problem 5: Blocking Playback Actor / UI Queries During Large Directory Scans
- **Issue:** If directory traversal and Symphonia file probing occurred inside the `sonar-bridge-coordinator` actor loop or while holding a write lock on `LibraryIndex`, scanning a large folder would stall playback telemetry polling, spectrum visualization, and UI queries.
- **Mitigation:** `LibraryService` executes `discover_audio_files` and `extract_file_metadata` completely outside the `RwLock`, acquiring the write lock only for the sub-millisecond in-memory BTree reconciliation phase. Furthermore, `BridgeService` exposes `LibraryService` via `Arc` so `bridge_scan_directory` and `bridge_search_library` run on FRB worker threads without blocking the 20ms playback coordinator loop.

### Problem 6: Premature Buffer Drain in Asynchronous Bridge Integration Tests
- **Issue:** In `tests/library_application_tests.rs`, `test_library_operations_while_playback_is_active` initially synthesized a short 2-second WAV file to test concurrent scanning while audio played. Under full-suite CPU load, the background decoder and mock sink drained the 2-second buffer in `<150ms`, causing the coordinator to transition to `Stopped` before the test asserted active playback.
- **Mitigation:** We increased the synthesized test audio duration to 30 seconds and paired it with canonical fixtures (`sample.wav`, `sample.flac`) in the handoff test, ensuring deterministic playback state assertions regardless of thread scheduling latency.

### Problem 7: FRB v2 `u64`/`usize` to Dart `BigInt` Type Mapping in Widget Tests
- **Issue:** Flutter Rust Bridge v2 maps Rust `u64` and `usize` fields (`durationMs`, `trackCount`, `albumCount`, `filesDiscovered`, etc.) to Dart `BigInt`. In Dart widget tests (`test/library_widget_test.dart`), using integer literals or `const` constructors on generated DTOs containing `BigInt.from(...)` caused Dart compilation errors because `BigInt.from` is not a `const` constructor.
- **Mitigation:** Updated test fixture instantiations to use `BigInt.from(...)` without enclosing `const` contexts, resulting in clean compilation and 100% passing Flutter widget and contract tests.

---

## 4. Verification & Quality Gates Summary

| Verification Gate | Command | Result |
|---|---|---|
| **Rust Formatting** | `cargo fmt -- --check` | **PASS** (Zero diffs) |
| **Rust Linting** | `cargo clippy --all-targets --all-features -- -D warnings` | **PASS** (Zero warnings) |
| **Rust Unit & Integration Tests** | `cargo test --all-targets --all-features` | **PASS** (199 passed, 0 failed) |
| **Headless / No-Flutter Build** | `cargo test --no-default-features` | **PASS** (Clean feature isolation) |
| **Flutter Static Analysis** | `flutter analyze` | **PASS** (No issues found) |
| **Flutter Widget & Bridge Tests** | `flutter test` | **PASS** (14 passed, 0 failed) |

### New Test Suites Added in S6.3
1. **`src/library/discovery.rs` (9 unit tests):** Format detection, nested directory traversal, POSIX/Windows verbatim path normalization, symlink target deduplication, dangling symlink resilience, and inaccessible subdirectory handling.
2. **`src/decoder/format.rs` & `tests/metadata_extraction_tests.rs` (18 tests):** Date precedence, malformed date/number rejection, WAV/FLAC/MP3/OGG tag extraction, empty and corrupted file error reporting.
3. **`src/domain/` & `tests/domain_integration_tests.rs` (30+ unit & integration tests):** `Track`, `Album`, and `Artist` construction from extracted metadata, duration edge-case validation, album title collision avoidance, and filename stem fallbacks.
4. **`tests/library_index_tests.rs` (12 integration tests):** Relational insertion, scalar tag replacement, cascading album/artist cleanup, multi-origin symlink fallback, partial scan protection, and deterministic search tie-breaking.
5. **`tests/library_application_tests.rs` (5 end-to-end tests):** Direct `LibraryService` scan/query lifecycle, partial scan resilience, FFI bridge scan/search workflow, track/album playback handoff to `PlaybackCoordinator`, and concurrent scanning during active playback.
6. **`apps/flutter/test/library_widget_test.dart` (5 widget tests):** Empty library state, scanning progress indicator, error banner display and dismissal, Tracks/Albums/Artists tab switching, empty search state, and track/album playback handoff triggers.