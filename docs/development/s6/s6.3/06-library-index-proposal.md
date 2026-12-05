# SONAR — S6.3.5 In-Memory Library Index Specification (Final Design Closure)

- **Sprint:** S6.3 — Audio Library & Metadata Foundation
- **Phase:** 5 — In-Memory Library Index
- **Branch:** `feature/s6.3-audio-library-metadata`
- **Status:** Final Design Closure Specification (Pre-Implementation Revision)
- **Document Path:** `docs/development/s6/s6.3/06-library-index-proposal.md`

---

## 1. Executive Summary & Design Scope

This specification defines the finalized architecture, data structures, mutation contracts, referential consistency invariants, and transactional reconciliation lifecycle for the in-memory `LibraryIndex` subsystem (`src/library/index.rs`).

This document incorporates the final architectural review clarifications:
1. **Path-Level Discovery-Origin Tracking:** Granular `DiscoveryOrigin` records tracking individual discovery paths and source paths per canonical `TrackId`, enabling safe symlink removal, source path fallback selection, and exact root-scoped reconciliation without changing Phase 2 canonical identity rules.
2. **Authoritative vs. Sparse Metadata Merge Semantics:** Strict distinction between missing/fallback tags (preserved non-destructively) and authoritative rescan updates (replacing obsolete artist associations and triggering cascading entity pruning).
3. **Explicit `AlbumId` Identity Migration Contract:** Formal classification of the namespaced length-prefixed identity change as an internal domain identity migration across the pre-persistence S6.3 boundary, documenting all observable string and ordering interfaces.
4. **Complete Album & Artist Lifecycle:** Mathematical bidirectional invariants governing Track $\leftrightarrow$ Album and Track/Album $\leftrightarrow$ Artist existence.
5. **Transactional Reconciliation via Staged Index:** Validate $\rightarrow$ Plan $\rightarrow$ Invariant-Check $\rightarrow$ Swap (`std::mem::swap`) with explicit peak memory and invariant guarantees.
6. **Exhaustive Phase 5 Test Matrix:** 10 core verification areas covering atomicity, lifecycle cascading, multi-symlink drift, and search tie-breaking.

---

## 2. Public Contract & Identity Migration Review (`Album::derive_id`)

### 2.1 Interface & Observable Behavior Comparison

| Attribute | Existing Definition (`src/domain/album.rs`) | Proposed Design |
|---|---|---|
| **Rust Source Signature** | `pub fn derive_id(album_title: &str, artist_name: Option<&str>) -> Result<AlbumId, ValidationError>` | `pub fn derive_id(album_title: &str, artist_name: Option<&str>) -> Result<AlbumId, ValidationError>` |
| **Return Type & Errors** | `Result<AlbumId, ValidationError>` (rejects empty/blank title) | `Result<AlbumId, ValidationError>` (rejects empty/blank title) |
| **Identity String Format** | Artist-Present: `"{artist}::{title}"`<br>Artist-Absent: `"{title}"` | Artist-Present: `"A:<artist_bytes>:<artist><album_bytes>:<album>"`<br>Artist-Absent: `"N:<album_bytes>:<album>"` |
| **Source Call Compatibility** | **100% Source-Compatible** (Signature and parameter types identical) | **100% Source-Compatible** (Signature and parameter types identical) |
| **Observable Behavioral Compatibility** | **Identity Migration** (String values, equality, and lexical ordering change) | **Identity Migration** (String values, equality, and lexical ordering change) |

### 2.2 Observable Surface & Consumer Audit

`AlbumId` wraps a `String` via the `define_identifier!` macro and exposes its inner representation through:
- `.as_str() -> &str` and `.into_inner() -> String`
- `std::fmt::Display` and `std::fmt::Debug`
- `PartialEq`, `Eq`, `Hash`, `PartialOrd`, and `Ord`

**Consumer Audit:**
1. `src/domain/album.rs:116`: `Album::from_extracted` deriving album identity from extracted metadata.
2. `src/domain/track.rs:289`: `Track::from_extracted` deriving matching `AlbumId` for foreign key linkage.
3. `src/domain/album.rs:208-315`: Unit tests asserting specific derived string formats (e.g., `"Queen::Greatest Hits"`).
4. No external database, disk persistence, or network wire protocol relies on `AlbumId` formatting during S6.3.

### 2.3 Migration Classification
- **Classification:** **Internal Domain Identity Migration across the Pre-Persistence S6.3 Boundary.**
- While Rust source call sites require zero signature changes, the observable string representation of `AlbumId` changes intentionally to eliminate cross-namespace collisions (e.g., artist `"Queen"` titled `"Greatest Hits"` colliding with an artist-absent release titled `"Queen::Greatest Hits"`).
- Unit tests asserting legacy string formats will be updated as part of Phase 5 implementation.

---

## 3. Data Structures & Path-Level Discovery-Origin Tracking

```rust
use std::collections::{BTreeSet, HashMap, HashSet};
use std::path::PathBuf;
use crate::domain::identifiers::{AlbumId, ArtistId, TrackId};
use crate::domain::models::{Album, Artist, Track};

/// Path-level record of a specific discovery encounter for a canonical track.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct DiscoveryOrigin {
    /// Normalized directory root that initiated this discovery scan.
    pub discovery_root: String,
    /// Exact normalized path where the entry was encountered (may be a symlink).
    pub discovery_path: String,
    /// Filesystem path to use when opening the file for audio playback.
    pub source_path: PathBuf,
}

pub struct LibraryIndex {
    /// Authoritative primary track storage keyed by canonical TrackId.
    tracks: HashMap<TrackId, Track>,
    /// Authoritative primary artist storage keyed by canonical ArtistId.
    artists: HashMap<ArtistId, Artist>,
    /// Authoritative primary album storage keyed by derived AlbumId.
    albums: HashMap<AlbumId, Album>,

    /// Secondary Index: ArtistId -> sorted set of TrackIds performing on the track.
    track_artists: HashMap<ArtistId, BTreeSet<TrackId>>,
    /// Secondary Index: ArtistId -> sorted set of AlbumIds credited as album artist.
    album_artists: HashMap<ArtistId, BTreeSet<AlbumId>>,
    /// Secondary Index: AlbumId -> sorted set of TrackIds contained in the album.
    album_tracks: HashMap<AlbumId, BTreeSet<TrackId>>,

    /// Granular Path-Level Discovery Origin Tracking:
    /// Canonical TrackId -> Set of distinct DiscoveryOrigins.
    track_origins: HashMap<TrackId, HashSet<DiscoveryOrigin>>,
}
```

### 3.1 Strict Invariants

* **Invariant 1: Album Existence Invariant**
  $$\forall\, \text{alb} \in \text{self.albums.keys}(), \quad \vert{}\text{self.album\_tracks}[\text{alb}]\vert{} \ge 1$$
  An `Album` exists in `self.albums` if and only if at least one indexed `Track` in `self.tracks` references it. If the track count falls to zero, the `Album` entity and its secondary references are immediately purged.

* **Invariant 2: Artist Existence Invariant**
  $$\forall\, \text{art} \in \text{self.artists.keys}(), \quad \vert{}\text{self.track\_artists}[\text{art}]\vert{} + \vert{}\text{self.album\_artists}[\text{art}]\vert{} \ge 1$$
  An `Artist` exists in `self.artists` if and only if it has at least one valid track association or album association. If both reference sets become empty, the `Artist` entity is immediately pruned.

* **Invariant 3: Bidirectional Referential Consistency**
  * $$\forall\, (\text{trk\_id}, \text{trk}) \in \text{self.tracks} : \forall\, \text{art\_id} \in \text{trk.artists}, \quad \text{trk\_id} \in \text{self.track\_artists}[\text{art\_id}] \land \text{art\_id} \in \text{self.artists}$$
  * $$\forall\, (\text{trk\_id}, \text{trk}) \in \text{self.tracks} : \text{trk.album} = \text{Some}(\text{alb\_id}) \implies \text{trk\_id} \in \text{self.album\_tracks}[\text{alb\_id}] \land \text{alb\_id} \in \text{self.albums}$$
  * $$\forall\, (\text{alb\_id}, \text{alb}) \in \text{self.albums} : \forall\, \text{art\_id} \in \text{alb.artists}, \quad \text{alb\_id} \in \text{self.album\_artists}[\text{art\_id}] \land \text{art\_id} \in \text{self.artists}$$

* **Invariant 4: Non-Empty Discovery Origins Invariant**
  $$\forall\, \text{trk\_id} \in \text{self.tracks.keys}(), \quad \vert{}\text{self.track\_origins}[\text{trk\_id}]\vert{} \ge 1$$
  A `Track` exists in `self.tracks` if and only if it has at least one active, validated `DiscoveryOrigin`. Furthermore, `track.file_path` must match the `source_path` of an active origin in `self.track_origins[trk_id]`.

---

## 4. Granular Discovery-Origin Tracking & Symlink Reconciliation Lifecycle

### 4.1 Tripartite Path Concepts

* **Discovery Path (`origin.discovery_path: String`):** Normalized path where the file was encountered (e.g. `C:/Music/Links/album_alias/01.flac`).
* **Canonical Identity Path (`TrackId == DiscoveredAudioFile::normalized_path`):** Normalized canonical target identity (e.g. `D:/Archive/Audio/01.flac`), serving as primary key in `self.tracks`.
* **Original Source Path (`origin.source_path: PathBuf` and `track.file_path: PathBuf`):** Filesystem path retained for opening the file during audio decoding.

### 4.2 Multi-Origin Scenarios & Deterministic Lifecycle

```text
[Scan of Root: "C:/Music"]
   ├── Encounter 1: Direct File "C:/Music/Rock/01.flac"      ──► Target: "C:/Music/Rock/01.flac"
   ├── Encounter 2: Symlink A   "C:/Music/LinkA/01.flac"     ──► Target: "D:/Archive/01.flac"
   └── Encounter 3: Symlink B   "C:/Music/LinkB/01.flac"     ──► Target: "D:/Archive/01.flac"

[track_origins for Canonical Track "D:/Archive/01.flac"]:
   ├── Origin A: { root: "C:/Music", path: "C:/Music/LinkA/01.flac", source: "C:/Music/LinkA/01.flac" }
   └── Origin B: { root: "C:/Music", path: "C:/Music/LinkB/01.flac", source: "C:/Music/LinkB/01.flac" }
```

### 4.3 Reconciliation Contract for Granular Origins

When reconciling a directory scan for root $R$:

1. **Partition Existing Origins:**
   * For every indexed track $T$, partition `track_origins[T]` into origins belonging to root $R$ vs origins belonging to other roots $R' \neq R$.
2. **Diff Root Origins:**
   * Let $\text{Observed}(R, T)$ be the set of `discovery_paths` observed for $T$ during the current scan of $R$.
   * Remove any origin in `track_origins[T]` where $\text{discovery\_root} == R$ and $\text{discovery\_path} \notin \text{Observed}(R, T)$ (unless protected by an unobserved/error condition).
   * Insert all newly observed origins for $(R, T)$.
3. **Source Path Selection & Fallback:**
   * If the origin providing `track.file_path` is removed, but other origins remain for $T$ (either in $R$ or other roots $R'$), update `track.file_path` to the `source_path` of an active, remaining origin (preferring direct root paths over symlink paths).
4. **Final Pruning Rule:**
   * If $\vert{}\text{track\_origins}[T]\vert{} == 0$, track $T$ is completely removed from `self.tracks`, triggering cascading album and artist cleanup.
   * If $\vert{}\text{track\_origins}[T]\vert{} \ge 1$, track $T$ is preserved, ensuring external symlink deletion does not delete tracks that are still discovered through other paths or roots.

---

## 5. Authoritative vs. Sparse Metadata Merge & Replacement Semantics

### 5.1 The Metadata Staleness Problem

A pure set-union merge policy prevents accidental erasure on sparse extraction, but causes stale metadata to persist indefinitely (e.g. if an album originally tagged with `[Artist A, Artist B]` is retagged authoritatively to `[Artist A]`, set-union would keep `Artist B` forever).

### 5.2 Metadata Completeness Model

```rust
/// Describes the provenance and completeness of incoming entity metadata.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MetadataProvenance {
    /// Authoritative tag explicitly present in the scanned audio container.
    Authoritative,
    /// Fallback tag synthesized from track artist or directory name when primary tag is missing.
    Fallback,
    /// Partial or unverified tag extracted during sparse probing.
    Partial,
}
```

### 5.3 Deterministic Merge & Replacement Rules

* **Rule 1: Album Artist Credits (`Album.artists`)**
  * **Authoritative Tag Update:** When a track with `AudioTags.album_artist = Some(...)` is upserted:
    * If existing album metadata was `Fallback` or if this upsert is part of an authoritative rescan, the album's artist association list is replaced by the authoritative artist list:
      $$\text{album.artists} = \text{incoming.artists}$$
    * Any artist previously credited on the album that is no longer in `incoming.artists` has its `album_artists` reference removed and is pruned from `self.artists` if total references drop to zero.
  * **Sparse / Missing Tag:** When an incoming track has `AudioTags.album_artist = None` (falling back to track artist):
    * Do not replace existing album artists; preserve existing `album.artists` to avoid overwriting a verified compilation/album artist tag.
* **Rule 2: Scalar Fields (`release_year`, `artwork_uri`)**
  * **Incoming `Some(val)` vs. Existing `None`:** Adopt incoming `Some(val)`.
  * **Incoming `Some(new_val)` vs. Existing `Some(old_val)`:** When incoming metadata is `Authoritative`, replace with `new_val`.
  * **Incoming `None` vs. Existing `Some(old_val)`:** Retain existing `Some(old_val)` (non-destructive preservation).
* **Rule 3: Single-Upsert Duplicate Entities**
  * If an upsert payload supplies duplicate `ArtistId` instances, they are deduplicated deterministically via set unification prior to validation.

---

## 6. Complete Album & Artist Lifecycle Semantics

```text
[Track Discovered / Reconciled]
              │
              ▼
   Album exists in index?
      ├── YES ──► Apply Section 5 replacement/merge & attach track to album_tracks
      └── NO  ──► Insert Album into self.albums, register album_artists, attach track
              │
              ▼
    [Track Mutation / Removal / Origin Revocation]
              │
              ▼
   Track removed or reassigned?
      ├── Remove TrackId from old album_tracks[old_album_id]
      │
      ▼
   len(album_tracks[old_album_id]) == 0 ?
      ├── NO  ──► Retain Album (sibling tracks remain)
      └── YES ──► PRUNE ALBUM:
                    1. Remove old_album_id from self.albums
                    2. Remove old_album_id from self.album_tracks
                    3. For each art_id in old_album.artists:
                         Remove old_album_id from self.album_artists[art_id]
                         Prune self.album_artists key if empty
                         Evaluate ref_count(art_id):
                           If track_artists[art_id] == 0 AND album_artists[art_id] == 0:
                             Remove art_id from self.artists
```

---

## 7. Transactional Reconciliation Design ($\text{Validate} \rightarrow \text{Plan} \rightarrow \text{Invariant-Check} \rightarrow \text{Swap}$)

### 7.1 Selected Strategy: Staged Index + Atomic State Replacement

To guarantee atomicity without error-prone in-place rollbacks:

1. `let mut staged = self.clone();`
2. Apply all planned removals, updates, insertions, and origin adjustments to `staged`.
3. Verify Invariants 1, 2, 3, and 4 across the entire `staged` index.
4. If validation or invariant checks fail, drop `staged` (original index remains completely untouched).
5. If and only if all checks succeed: `std::mem::swap(self, &mut staged)`.

### 7.2 Peak Memory & Thread Safety

* **Memory Overhead:** Staging index allocation doubles peak memory during reconciliation. A baseline catalog of 100,000 tracks is estimated at $\sim 50\text{ MB}$ base ($\sim 100\text{ MB}$ peak during rescan). This is a planning assumption and will be benchmarked during implementation.
* **Thread Safety:** `LibraryIndex` is a single-threaded in-memory domain catalog. During mutation, no concurrent readers access the instance. In Phase 6, thread-safe access will be governed by standard synchronization wrappers (`Arc<RwLock<LibraryIndex>>`).

---

## 8. Substring Search & Browsing Contracts

### 8.1 Browsing APIs

* `tracks_by_artist(artist_id)`: Ordered by `title.to_lowercase()`, tie-broken by `TrackId`.
* `tracks_by_album(album_id)`: Ordered by `disc_number`, then `track_number`, then `TrackId`.
* `albums_by_artist(artist_id)`: Ordered by `release_year` (descending), then `title.to_lowercase()`, then `AlbumId`.

### 8.2 Substring Search Engine

```rust
pub fn search(&self, query: &str) -> Vec<&Track>
```

* **Query Preprocessing:** Trims whitespace. If empty, returns `Vec::new()`.
* **Unicode Case-Insensitive Matching:** Uses `str::to_lowercase()` matching across `track.title`, credited `artist.name`, and `album.title`.
* **Deterministic Sort & Tie-Breaking:** Primary sort by `track.title.to_lowercase()`. **Tie-breaking:** Where titles are identical or differ only by case, ties are broken deterministically by `track.id.cmp(&other.id)`.
* **Complexity Bound:** $O(N + R \log R)$ where $N$ is total tracks and $R$ is matched count.

---

## 9. Comprehensive Phase 5 Test Matrix

| Test Area | Target Verification | Invariant Verified |
| :--- | :--- | :--- |
| **Path-Level Origin Removal** | Two symlinks in same root target same file; remove one symlink; rescan; verify track survives and active origin updates. | Invariant 4 (Non-Empty Origins) |
| **Source Path Fallback** | Original source symlink removed while second symlink remains; verify `track.file_path` updates to active surviving path. | Invariant 4 & Playback Integrity |
| **Multi-Root Origin Survival** | File discovered in Root A and Root B; rescan Root A with file deleted; verify track survives via Root B origin. | Multi-Root Consistency |
| **Album Lifecycle: Final Track** | Remove final track of an album; verify album is purged from `self.albums` and `self.album_tracks`. | Invariant 1 (Album Existence) |
| **Cascading Artist Pruning** | Artist on track and album; remove track (artist survives via album); remove album track (album and artist both purged). | Invariants 1 & 2 |
| **Authoritative Artist Replacement** | Album artist credits update from `[A, B]` to `[A]`; verify `B` is removed from album and pruned if unreferenced. | Invariant 2 & Authoritative Merge |
| **Sparse Tag Preservation** | Rescan track with missing album artist tag does not wipe existing richer album artist record. | Non-Destructive Fallback |
| **Reconciliation Atomicity** | Injected validation failure on track #3 of 5 during rescan leaves index completely untouched. | Transactional Atomicity |
| **Reconciliation Validation** | Upsert with mismatched `AlbumId` or missing `ArtistId` returns `Err(LibraryIndexError)` and zero mutations. | Referential Integrity |
| **Search Deterministic Tie-Breaker** | Tracks with identical lowercase titles (e.g. `"SONG"` and `"song"`) sort deterministically via `TrackId`. | Deterministic Search |

---

## 10. Implementation Boundaries & Prohibitions

* **In-Memory Only:** Strictly `std::collections::{HashMap, BTreeSet, HashSet}`. No database engines or disk serialization.
* **Audio Isolation:** Zero modifications to `src/audio/`, `PlaybackController`, or real-time threads.
* **On-Demand Execution:** Zero background thread file watchers.
* **Zero External Dependencies:** Built strictly on Rust `std` and existing workspace crates.
* **Public API Exports (`src/library/mod.rs`):**

```rust
pub use index::{
    DiscoveryOrigin, LibraryIndex, LibraryIndexError, MetadataProvenance,
    ReconciliationReport, UpsertTrackResult,
};
```