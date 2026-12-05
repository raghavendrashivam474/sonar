# SONAR — S6.3.5 In-Memory Library Index Specification (Final Design Closure)

- **Sprint:** S6.3 — Audio Library & Metadata Foundation
- **Phase:** 5 — In-Memory Library Index
- **Branch:** `feature/s6.3-audio-library-metadata`
- **Status:** Final Design Closure Specification (Pre-Implementation Revision)
- **Document Path:** `docs/development/s6/s6.3/06-library-index-proposal.md`

---

## 1. Executive Summary & Design Scope

This specification defines the finalized architecture, data structures, mutation contracts, referential consistency invariants, and transactional reconciliation lifecycle for the in-memory `LibraryIndex` subsystem (`src/library/index.rs`).

This document incorporates all final architectural review corrections:
1. **Metadata Provenance & Authoritative Replacement:** Explicit field-level provenance (`Authoritative`, `Fallback`, `Unavailable`) distinguishing intentional tag deletions (`Authoritative(None)`) from unavailable tags (`Unavailable`), with authoritative collection replacement for album/track artists and cascading pruning.
2. **Discovery-Origin Reconciliation Safeguards:** Reuses Phase 2 lexical normalizers (`normalize_path`), guarantees protection of origins under `inaccessible_directories` or in `discovery.issues`, and enforces deterministic source-path fallback when origins disappear.
3. **Corrected `AlbumId` Compatibility Classification:** Formally classified as a **Deliberate public representation change within the pre-persistence S6.3 development boundary**, documenting observable effects across `.as_str()`, `Display`, `Debug`, `Ord`, `Hash`, and unit tests.
4. **Complete Album & Artist Lifecycle:** Mathematical bidirectional invariants governing Track $\leftrightarrow$ Album and Track/Album $\leftrightarrow$ Artist existence.
5. **Transactional Reconciliation via Staged Index:** Validate $\rightarrow$ Plan $\rightarrow$ Invariant-Check $\rightarrow$ State Replacement (`std::mem::swap` under exclusive borrow `&mut self`), with documented peak memory trade-offs.
6. **Exhaustive Phase 5 Test Matrix:** 10 core verification areas covering atomicity, lifecycle cascading, multi-symlink drift, and search tie-breaking.

---

## 2. Public Contract & Identity Migration Review (`Album::derive_id`)

### 2.1 Interface & Observable Surface Comparison

| Attribute | Existing Definition (`src/domain/album.rs`) | Proposed Design |
|---|---|---|
| **Rust Source Signature** | `pub fn derive_id(album_title: &str, artist_name: Option<&str>) -> Result<AlbumId, ValidationError>` | `pub fn derive_id(album_title: &str, artist_name: Option<&str>) -> Result<AlbumId, ValidationError>` |
| **Return Type & Errors** | `Result<AlbumId, ValidationError>` (rejects empty/blank title) | `Result<AlbumId, ValidationError>` (rejects empty/blank title) |
| **Identity String Format** | Artist-Present: `"{artist}::{title}"`<br>Artist-Absent: `"{title}"` | Artist-Present: `"A:<artist_bytes>:<artist><album_bytes>:<album>"`<br>Artist-Absent: `"N:<album_bytes>:<album>"` |
| **Source Call Compatibility** | **100% Source-Compatible** (Signature and parameter types identical) | **100% Source-Compatible** (Signature and parameter types identical) |
| **Observable Behavioral Compatibility** | **Deliberate Public Representation Change** (Underlying string, Display, Debug, equality, and ordering change) | **Deliberate Public Representation Change** (Underlying string, Display, Debug, equality, and ordering change) |

### 2.2 Observable Surface & Consumer Impact Analysis

`AlbumId` wraps an inner `String` via the `define_identifier!` macro and exposes its representation through:
- Direct string inspection: `.as_str() -> &str` and `.into_inner() -> String`.
- Formatted output: `std::fmt::Display` and `std::fmt::Debug`.
- Identity semantics: `PartialEq`, `Eq`, `Hash`, `PartialOrd`, and `Ord`.

**Impact on Consumers & Existing Code:**
1. **Source Call Sites:** `Album::from_extracted` (`src/domain/album.rs:116`) and `Track::from_extracted` (`src/domain/track.rs:289`) call `Album::derive_id` without inspecting the string format; these call sites remain 100% source-compatible.
2. **Unit Test Assertions:** Existing domain tests in `src/domain/album.rs` asserting legacy string literals (e.g. `assert_eq!(id_queen.as_str(), "Queen::Greatest Hits")`) will be updated to assert the new namespaced format (`"A:5:Queen13:Greatest Hits"`).
3. **Ordering and Equality:** Any collection or algorithm ordering `AlbumId` instances lexicographically will observe changes reflecting the `"A:"` and `"N:"` namespace prefixes.
4. **Persistence & Wire Formats:** S6.3 is strictly an in-memory development boundary. No serialized database, disk cache, or external network wire protocol depends on `AlbumId`.

### 2.3 Compatibility Classification
- **Official Classification:** **Deliberate public representation change within the pre-persistence S6.3 development boundary.**
- This change is intentional and necessary: it eliminates delimiter collisions and cross-namespace spoofing (e.g. artist `"Queen"` titled `"Greatest Hits"` colliding with an artist-absent release titled `"Queen::Greatest Hits"`).
- No external wire-format or disk-persisted compatibility is promised during S6.3.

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
    /// Normalized directory root that initiated this discovery scan (via Phase 2 normalizer).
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
  A `Track` exists in `self.tracks` if and only if it has at least one active `DiscoveryOrigin`. Furthermore, `track.file_path` must equal the `source_path` of an active origin in `self.track_origins[trk_id]`.

---

## 4. Granular Discovery-Origin Tracking & Reconciliation Safeguards

### 4.1 Path Normalization Standards (Reuse Phase 2)

All paths within `DiscoveryOrigin` and reconciliation queries must strictly use Phase 2's canonical normalizers (`crate::library::discovery::normalize_path` and `normalize_lexical_path`):

* `origin.discovery_root`: Result of `normalize_path(root)`.
* `origin.discovery_path`: Result of `normalize_path(entry_path)`.
* `TrackId`: Derived strictly from `DiscoveredAudioFile::normalized_path` (which resolves symlinks to canonical targets where accessible).
* `origin.source_path`: Direct `PathBuf` retained for OS file opening (`std::fs::File::open`).

### 4.2 Reconciliation Safeguards for Inaccessible Directories & Scan Issues

A partial or faulty scan must never be interpreted as proof that files have disappeared. Reconciliation strictly protects existing origins under any uncertain subtree:

```text
[Reconciliation Scan of Root R]
   │
   ├── Build Protected Path Set:
   │     1. Any origin whose `discovery_path` has a component prefix matching any directory in
   │        `discovery.inaccessible_directories` (using std::path::Component boundary matching).
   │     2. Any origin whose `discovery_path` matches an entry in `discovery.issues`.
   │     3. Any origin whose canonical target failed metadata extraction (`extraction_failures`).
   │
   └── Reconciliation Decision for Origin O (where O.discovery_root == R):
         ├── O is observed in current clean scan ──► Keep / Update Origin
         ├── O is in Protected Path Set          ──► PRESERVE ORIGIN (Protected from deletion)
         └── O is In-Scope AND NOT Observed AND NOT Protected ──► Safely Remove Origin
```

### 4.3 Multi-Origin Scenarios & Deterministic Lifecycle

| Scenario | Reconciliation Behavior | Invariant Impact |
| :--- | :--- | :--- |
| **Multiple symlinks to same target** | Each link generates a distinct `DiscoveryOrigin`. Track is indexed once under canonical `TrackId`. | `track_origins[id]` holds $N$ origins. |
| **Removal of one symlink (sibling remains)** | The disappeared link's origin is removed from `track_origins[id]`. Remaining origin persists; track remains indexed. | Invariant 4 satisfied ($\vert{}\text{track\_origins}[id]\vert{} \ge 1$). |
| **Source-Path Fallback Selection** | If the origin matching `track.file_path` disappears, `track.file_path` is updated to the `source_path` of a surviving origin (preferring direct root paths over symlinks). | Invariant 4 preserved without playback failure. |
| **Inaccessible Directory Encountered** | Origins under inaccessible subtrees are marked Protected and preserved. | Zero false-positive deletions during disk unmount or permission denial. |
| **Final Origin Disappears** | When $\vert{}\text{track\_origins}[id]\vert{} == 0$, the `Track` is purged from `self.tracks`, cascading to albums and artists. | Invariants 1, 2, 3, and 4 maintained. |

---

## 5. Metadata Provenance & Authoritative Replacement Semantics

### 5.1 Field-Level Provenance & Conflict Ranking

To allow authoritative tag updates to remove obsolete associations while preventing sparse extractions from accidentally wiping richer existing metadata, we introduce field-level metadata provenance:

```rust
/// Provenance level of an extracted metadata property.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MetadataProvenance {
    /// Partial or unverified tag extracted during sparse probing.
    Partial = 0,
    /// Fallback tag synthesized from track artist or directory name when primary tag is missing.
    Fallback = 1,
    /// Authoritative tag explicitly present in the scanned audio container.
    Authoritative = 2,
}

/// A metadata property bundled with its extraction provenance.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProvenancedField<T> {
    /// The container tag authoritatively contained this value.
    Authoritative(T),
    /// The value was synthesized via fallback logic (e.g. track artist used for album).
    Fallback(T),
    /// The tag was not present or unavailable in the scanned container.
    Unavailable,
}
```

**Conflict Resolution Hierarchy:**

$$\text{Authoritative} > \text{Fallback} > \text{Partial}$$

An incoming field replaces an existing field if and only if the incoming provenance is strictly greater than or equal to the existing field's recorded provenance.

### 5.2 Field-by-Field Replacement Rules

1. **Album Artist Associations (`Album.artists`)**
   * **Incoming `Authoritative(Vec<ArtistId>)`:**
     * Replaces existing album artist associations. Obsolete artists no longer present in incoming list are removed from `self.album_artists`.
     * Prunes removed artists from `self.artists` if and only if their total reference count ($\text{track\_artists} + \text{album\_artists}$) drops to zero.
   * **Incoming `Fallback(Vec<ArtistId>)`:**
     * Only updates album artists if existing album metadata is currently `Fallback` or unset. Never overwrites existing `Authoritative` album artists.
   * **Incoming `Unavailable`:**
     * Preserves existing `album.artists` non-destructively. Missing tags on a single rescan track cannot erase previously verified compilation or album artist tags.
2. **Track Artist Associations (`Track.artists`)**
   * **Incoming `Authoritative(Vec<ArtistId>)`:**
     * Replaces track performing artists. Obsolete artists removed from `self.track_artists[art_id]`.
     * Cascadingly prunes artists whose total references drop to zero.
   * **Incoming `Unavailable` / `Partial`:**
     * Preserves existing track artist associations.
3. **Release Year (`Album.release_year` / `Track.year`)**
   * `Authoritative(Some(year))` $\rightarrow$ Replaces existing value with `Some(year)`.
   * `Authoritative(None)` $\rightarrow$ Explicit tag removal: clears existing value to `None`.
   * `Unavailable` $\rightarrow$ Preserves existing value non-destructively.
4. **Artwork URI (`Album.artwork_uri`)**
   * `Authoritative(Some(uri))` $\rightarrow$ Replaces existing URI with `Some(uri)`.
   * `Authoritative(None)` $\rightarrow$ Explicit artwork removal: clears existing URI to `None`.
   * `Unavailable` $\rightarrow$ Preserves existing URI non-destructively.

---

## 6. Complete Album & Artist Lifecycle Semantics

```text
[Track Discovered / Reconciled]
              │
              ▼
   Album exists in index?
      ├── YES ──► Apply Section 5 replacement rules & attach track to album_tracks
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

### 7.1 Architecture & State Replacement Semantics

To guarantee that validation or planning failures leave zero partial mutations:

1. `let mut staged = self.clone();`
2. Execute all planned removals, updates, insertions, and origin adjustments against `staged`.
3. Verify Invariants 1, 2, 3, and 4 across the entire `staged` index.
4. If validation or invariant checks fail, drop `staged` (original index remains completely untouched).
5. If and only if all checks succeed: `std::mem::swap(self, &mut staged)`.

### 7.2 Concurrency & Memory Clarifications

* **All-or-Nothing Replacement (Not Concurrency-Atomic):** `std::mem::swap` provides an all-or-nothing state replacement under exclusive mutable borrow (`&mut self`). It is not a lock-free or multi-threaded atomic primitive. Single-threaded domain index mutations must have exclusive access. Thread synchronization in Phase 6 will be managed at the coordinator boundary (e.g. `Arc<RwLock<LibraryIndex>>`).
* **Memory Trade-Off:** Cloning the catalog for staging doubles peak memory during rescan. A baseline catalog of 100,000 tracks is estimated at $\sim 50\text{ MB}$ base ($\sim 100\text{ MB}$ peak during rescan). This is documented as a planning assumption and will be benchmarked during implementation.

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
| **Inaccessible Subdirectory Safety** | Files under an inaccessible directory are marked Protected; rescan preserves their origins without deletion. | Reconciliation Safeguard |
| **Multi-Root Origin Survival** | File discovered in Root A and Root B; rescan Root A with file deleted; verify track survives via Root B origin. | Multi-Root Consistency |
| **Album Lifecycle: Final Track** | Remove final track of an album; verify album is purged from `self.albums` and `self.album_tracks`. | Invariant 1 (Album Existence) |
| **Cascading Artist Pruning** | Artist on track and album; remove track (artist survives via album); remove album track (album and artist both purged). | Invariants 1 & 2 |
| **Authoritative Artist Replacement** | Album artist credits update authoritatively from `[A, B]` to `[A]`; verify `B` is purged from album and pruned if unreferenced. | Invariant 2 & Authoritative Merge |
| **Sparse Tag Preservation** | Rescan track with missing album artist tag (`Unavailable`) does not wipe existing richer album artist record. | Non-Destructive Fallback |
| **Reconciliation Atomicity** | Injected validation failure on track #3 of 5 during rescan leaves index completely untouched. | Transactional Atomicity |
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
    ProvenancedField, ReconciliationReport, UpsertTrackResult,
};
```