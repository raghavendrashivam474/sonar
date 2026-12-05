# SONAR — S6.3 Sprint Overview
## Audio Library & Metadata Foundation

### Sprint Metadata
- **Sprint ID:** S6.3
- **Branch:** `feature/s6.3-audio-library-metadata`
- **Starting Baseline:** `main` at `de4be5c` (tag `v-0.0.6.2`)
- **Target Release:** `v-0.0.6.3`
- **Status:** In Progress (Audit & Proposal Complete)

### Primary Objective
Establish a reliable, testable, and efficient foundation for discovering local audio files, extracting metadata, and organizing them into an in-memory audio library without regressing the established S1–S6.2 playback engine and architecture.

### Key Deliverables
1. **Filesystem Discovery (`src/library/discovery.rs`):** Recursive directory scanning, extension/format validation (`.wav`, `.flac`, `.mp3`, `.ogg`), path normalization, and resilient error recovery.
2. **Metadata Extraction (`src/library/metadata.rs`):** Reusing Symphonia-backed `inspect_file` to probe headers without PCM decoding.
3. **Domain Integration (`src/domain/`):** Mapping discovered files to existing `Track`, `Artist`, and `Album` models using deterministic normalized file-path identifiers.
4. **In-Memory Library Index (`src/library/index.rs`):** Fast indexed lookups by track ID, artist, and album; case-insensitive substring search; deduplication on rescanning.
5. **Application Orchestration (`src/application/`):** Asynchronous scan management, background execution, and clean bridge to existing `PlaybackCoordinator`.
6. **Bridge & UI Integration (`src/bridge/`, `apps/flutter/`):** DTOs for library snapshots and search; Flutter library screen with folder selection, progress reporting, track browsing, search, and direct playback.
