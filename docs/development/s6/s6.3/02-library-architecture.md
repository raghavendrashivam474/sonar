# SONAR — S6.3 Library Architecture & Implementation Proposal (Revised)

## 1. Technical Proposal Summary
This document defines the revised technical design for the S6.3 Audio Library & Metadata Foundation, incorporating the mandatory architectural review clarifications while preserving all S1–S6.2 boundaries.

---

## 2. Track Identity Strategy (Location-Based Identity)
- **Basis:** For S6.3, a local track's `TrackId` is derived from its **normalized canonical file path**.
- **Scope & Limitations of Guarantee:**
  - Canonical-path identity is **location-based**, not content-based or permanently immutable.
  - Identity remains stable across metadata edits (e.g., changing title, artist, album, or track number tags in-place) and repeated scans of the same directory at the same location.
  - Identity **will change** if:
    1. A user renames the file or moves the music directory.
    2. A symbolic link target is relocated or resolves to a different canonical target.
    3. A removable or network volume is remounted at a different drive letter or mount point.
    4. Filesystem case-sensitivity rules change across platforms.
  - Content-based fingerprinting or persistent inode/UUID tracking is out of scope for S6.3 and deferred to future persistence milestones.
- **Path Normalization Rules:**
  - Uses `std::path::Path` component decomposition (`Component::Prefix`, `Component::RootDir`, `Component::Normal`) rather than naive string replacement.
  - Resolves `std::fs::canonicalize` when accessible, strips Windows verbatim prefixes (`\\?\C:\...` -> `C:/...` and `\\?\UNC\server\share` -> `//server/share`) via structured prefix inspection, and joins components with forward slashes (`/`).
  - Preserves the original `PathBuf` alongside the normalized path string so OS file opening remains exact.
  - Existing `TrackId` validation contracts in `src/domain/identifiers.rs` remain untouched.

---

## 3. Scoped Rescan Reconciliation Policy
When a directory root `R` is rescanned:
1. **Existing File:** If a discovered file's `TrackId` already exists in the index, its `Track` record and secondary index associations are updated in place.
2. **Newly Discovered File:** If the `TrackId` does not exist in the index, it is inserted.
3. **Stale / Removed File (Scoped Reconciliation):**
   - Reconciliation applies **strictly within the normalized directory scope `R`** that completed scanning (`Completed` or `CompletedWithIssues`, excluding any failed/inaccessible subdirectories within `R`).
   - Previously indexed tracks located under `R` (outside any inaccessible subdirectory of `R`) that are no longer present on disk are removed from the primary index and all secondary indexes.
   - **Safety Invariant:** Tracks outside scope `R`—or tracks inside a subdirectory that failed to open during the scan—are **never** removed. A failed root scan removes nothing.

---

## 4. Secondary Index Consistency
- `LibraryIndex` maintains:
  - Primary storage: `tracks: HashMap<TrackId, Track>`
  - Secondary artist index: `artists: HashMap<ArtistId, BTreeSet<TrackId>>`
  - Secondary album index: `albums: HashMap<AlbumId, BTreeSet<TrackId>>`
- **Atomic Update / Removal Invariant:**
  - Internal maps are private; mutation occurs only through explicit index methods (`upsert_track`, `remove_track`, `reconcile_scope`).
  - Before updating an existing `TrackId`, the index inspects the previous `Track` record, removes `TrackId` from its old `ArtistId` and `AlbumId` sets, and prunes any `ArtistId` or `AlbumId` key whose set becomes empty.
  - Only after old associations are purged are the new `ArtistId` and `AlbumId` associations inserted.

---

## 5. Metadata Extraction & Symphonia Probing Behavior
- **Probing vs. PCM Decoding:**
  - Metadata extraction uses Symphonia's container probing (`get_probe().format(...)`) and container metadata revisions (`probed.metadata` and `probed.format.metadata()`).
  - Depending on container format (ID3v2 headers in MP3, Vorbis comments in FLAC/OGG, RIFF INFO chunks in WAV), Symphonia may read metadata blocks or initial header packets beyond byte 0 of the file, but **never decodes audio packets into PCM samples**.
- **Verified Tag Mapping (Phase 3 Verification):**
  - Before modifying `AudioTags`, Phase 3 will inspect and test Symphonia's exact `StandardTagKey` emission for `TrackNumber`, `DiscNumber`, `Genre`, `Date`/`OriginalDate`, and `AlbumArtist`, including malformed tag values and partial date strings (e.g., `"2001"`, `"2001-03-12"`).

---

## 6. Scan Worker Lifecycle & Concurrency Governance
- **Single Active Scan Policy:**
  - Only one library scan may execute at a time per application instance.
  - If a scan request arrives while a scan is already `Running`, the coordinator rejects the duplicate request with a structured `ScanAlreadyInProgress` error (or cancels the prior scan only if explicitly requested).
- **Cancellation & Shutdown:**
  - The background scan worker holds an `Arc<AtomicBool>` cancellation token.
  - User cancellation or application `shutdown()` sets the token; the worker checks the token between directory/file operations, aborts cleanly without applying partial destructive reconciliation, and joins within bounded time.
- **Non-Blocking Progress & Result Delivery:**
  - Progress counters (`files_discovered`, `files_indexed`, `errors`) and state (`Idle`, `Scanning`, `Completed`, `Cancelled`, `Failed`) are updated via lock-free atomics or non-blocking channel messages drained by the coordinator, never blocking the 50 Hz bridge lifecycle loop or real-time audio callback.
