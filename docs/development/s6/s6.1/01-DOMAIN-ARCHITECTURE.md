# SONAR - S6.1 Domain Architecture & Module Boundaries

**Sprint:** S6.1 - Domain Models & Queue Foundation  
**Conforms To:** `docs/architecture/COMPONENT-BOUNDARIES.md`, `docs/architecture/DEPENDENCY-RULES.md`

---

## 1. Domain Layer Responsibility

The `src/domain` module establishes SONAR's pure music-domain layer. It defines:

1. **Identity:** Strongly typed, validated entity identifiers (`TrackId`, `ArtistId`, `AlbumId`, `PlaylistId`, `QueueEntryId`).
2. **Core Music Entities:** `Track`, `TrackSource`, `Artist`, `Album`, and `Playlist`.
3. **Playback Domain Rules:** State invariants, valid transition events, and reconciliation with the audio engine's `PlaybackState`.
4. **Playback Queue Foundation:** `Queue` and `QueueEntry` state machine for deterministic track ordering, manipulation, and navigation.
5. **Typed Domain Errors:** Structured error variants (`DomainError`) with zero dependency on UI strings or infrastructure exceptions.

---

## 2. Dependency Rules & Isolation Contract

```text
[ Presentation: CLI / TUI / Flutter ]
                 |
                 v
      [ Bridge / Application ]
         |                |
         v                v
  [ Domain Layer ]   [ Audio Engine (playback, decoder, pipeline, output) ]

```

* **Allowed dependencies in `src/domain/`:** Rust standard library (`std`) only.
* **Forbidden dependencies in `src/domain/`:**
* `cpal`, `symphonia`, `flutter_rust_bridge`, `ratatui`, `crossterm`
* `std::fs` / filesystem operations
* Network or database drivers


* **Feature gate compatibility:** `pub mod domain;` is unconditionally compiled in `src/lib.rs`, so it is available in headless core (`--no-default-features`), CLI/TUI (default), and Flutter (`--features flutter`) builds.

---

## 3. Module Layout (Proposed)

```text
src/
└── domain/
    ├── mod.rs            # Public domain surface and module re-exports
    ├── identifiers.rs    # TrackId, ArtistId, AlbumId, PlaylistId, QueueEntryId
    ├── errors.rs         # DomainError, QueueError, ValidationError
    ├── track.rs          # Track, TrackSource, conversion from AudioFileMetadata
    ├── artist.rs         # Artist entity & validation
    ├── album.rs          # Album entity & validation
    ├── playlist.rs       # Playlist entity & deterministic track ordering
    ├── playback.rs       # Playback domain state & transition rules
    └── queue/
        ├── mod.rs        # Queue subsystem exports
        ├── model.rs      # Queue, QueueEntry
        ├── operations.rs # Insertion, removal, reordering, navigation
        └── tests.rs      # Queue unit & boundary tests

```

```