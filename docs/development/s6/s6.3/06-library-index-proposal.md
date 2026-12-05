# SONAR — S6.3.5 In-Memory Library Index Specification (Final Design Closure)

- **Sprint:** S6.3 — Audio Library & Metadata Foundation
- **Phase:** 5 — In-Memory Library Index
- **Branch:** `feature/s6.3-audio-library-metadata`
- **Status:** Final Design Closure Specification (Pre-Implementation)
- **Document Path:** `docs/development/s6/s6.3/06-library-index-proposal.md`

---

## 1. Executive Summary & Design Scope

This specification defines the finalized architecture, data structures, mutation contracts, referential consistency invariants, and transactional reconciliation lifecycle for the in-memory `LibraryIndex` subsystem (`src/library/index.rs`).

This document consolidates and closes all architectural review items:
1. **Complete Album Lifecycle & Pruning:** Mathematical bidirectional invariants governing Track $\leftrightarrow$ Album and Track/Album $\leftrightarrow$ Artist lifecycles.
2. **Transactional Reconciliation:** Invariant-enforced Validate $\rightarrow$ Plan $\rightarrow$ Apply execution backed by a staging index and atomic state replacement (`std::mem::swap`).
3. **Tripartite Path Identity & Symlink Policy:** Rigorous distinction between Discovery Path, Canonical Identity Path, and Original Source Path, preserving discovery-origin tracking across rescan scopes without altering Phase 2 normalizers.
4. **Deterministic Entity Conflict & Non-Destructive Merge Policy:** Deterministic field-level richness preservation preventing metadata loss across rescan intervals.
5. **Public API Compatibility:** Complete review of `Album::derive_id`, confirming signature backward-compatibility and length-prefixed namespacing.
6. **Exhaustive Verification Matrix:** 10 core verification areas covering atomicity, lifecycle edge cases, symlink drift, and search sorting tie-breakers.

---

## 2. Public API Compatibility Review (`Album::derive_id`)

### 2.1 Interface Comparison

| Attribute | Existing Definition (`src/domain/album.rs`) | Proposed Design |
| :--- | :--- | :--- |
| **Signature** | `pub fn derive_id(album_title: &str, artist_name: Option<&str>) -> Result<AlbumId, ValidationError>` | `pub fn derive_id(album_title: &str, artist_name: Option<&str>) -> Result<AlbumId, ValidationError>` |
| **Return Type** | `Result<AlbumId, ValidationError>` | `Result<AlbumId, ValidationError>` |
| **Error Handling** | Rejects empty or whitespace-only `album_title` with `ValidationError` | Rejects empty or whitespace-only `album_title` with `ValidationError` |
| **Encoding Format** | Artist-Present: `"{artist}::{title}"`<br>Artist-Absent: `"{title}"` | Artist-Present: `"A:<artist_bytes>:<artist><album_bytes>:<album>"`<br>Artist-Absent: `"N:<album_bytes>:<album>"` |
| **Public Signature Breaking?** | **No** (Signature and type contract are identical) | **No** (Signature and type contract are identical) |

### 2.2 Call-Site Audit

A repository-wide scan identifies three call sites for `Album::derive_id`:

1. `src/domain/album.rs:116`: `Album::from_extracted` deriving album identity from extracted metadata.
2. `src/domain/track.rs:289`: `Track::from_extracted` deriving the matching `AlbumId` for foreign key linkage.
3. `src/domain/album.rs:208-235`: Unit tests validating ID derivation and collision resistance.

### 2.3 Migration & Compatibility Assessment

* **Rust API Compatibility:** Because the Rust function signature, parameter types, error enum variants, and return types remain identical, the change is **100% backward-compatible** for Rust callers.
* **In-Memory Volatility:** `AlbumId` values are ephemeral in-memory domain identifiers during S6.3; no persistent database or serialized wire format has been deployed.
* **Safety Guarantee:** The namespaced, byte-length-prefixed encoding eliminates cross-namespace collisions (e.g., artist `"Queen"` with title `"Greatest Hits"` colliding with an artist-absent release titled `"Queen::Greatest Hits"`). Delimiters inside artist names or titles (e.g., `"AC/DC"`, `"::"`, `"\0"`) cannot produce ambiguity.

---

## 3. Data Structures & Mathematical Invariant Model

```rust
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

    /// Discovery Origin Tracking: Normalized canonical TrackId -> Set of scanned discovery roots.
    /// Preserves discovery-origin knowledge when canonical file targets reside outside scanned roots.
    track_origins: HashMap<TrackId, HashSet<String>>,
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

---

## 4. Complete Album Lifecycle & Cascading Pruning Semantics

An `Album` is never created in isolation; it enters and departs the index strictly coupled to tracks.

```text
[Track Discovered with Album Tag]
              │
              ▼
   Album exists in index?
      ├── YES ──► Merge metadata (non-destructive) & add TrackId to album_tracks
      └── NO  ──► Insert Album into self.albums, register album_artists, attach track
              │
              ▼
    [Track Mutation / Removal / Rescan]
              │
              ▼
   Track updated or removed?
      ├── Album association changed or track deleted:
      │     Remove TrackId from old album_tracks[old_album_id]
      │
      ▼
   len(album_tracks[old_album_id]) == 0 ?
      ├── NO  ──► Retain Album (remaining tracks still reference it)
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

### 4.1 Step-by-Step Lifecycle Operations

* **Operation A: Album Insertion**
  1. Validated `Track` references `album_id`.
  2. If `self.albums.contains_key(&album_id)` is false:
     * Insert supplied `Album` into `self.albums`.
     * For each `art_id` in `album.artists`:
       * Register `art_id` in `self.artists` if not already present.
       * Add `album_id` to `self.album_artists.entry(art_id).or_default()`.
  3. Add `track.id` to `self.album_tracks.entry(album_id).or_default()`.

* **Operation B: Album Metadata Updates**
  When an incoming track provides updated album information (e.g., disc total, release year, artwork URI):
  1. Locate existing `Album` in `self.albums`.
  2. Apply Section 5 non-destructive merge policy.
  3. Re-evaluate `album.artists`:
     * If new artist IDs are introduced, insert them into `self.artists` and `self.album_artists`.
     * If artists were removed in the incoming record, prune associations and check the Artist Existence Invariant.

* **Operation C: Final Track Removal & Cascading Cleanup**
  When `remove_track(track_id)` is executed:
  1. Fetch and remove track from `self.tracks`.
  2. Clean track artist associations:
     * For each `art_id` in `track.artists`:
       * Remove `track_id` from `self.track_artists[art_id]`.
       * If `self.track_artists[art_id]` is empty, delete key.
       * Prune `art_id` from `self.artists` if and only if `self.album_artists.get(art_id)` is empty or absent.
  3. If `track.album` is `Some(ref album_id)`:
     * Remove `track_id` from `self.album_tracks[album_id]`.
     * If `self.album_tracks[album_id]` is empty:
       * Delete entry from `self.album_tracks`.
       * Remove `old_album` from `self.albums`.
       * For each `alb_art_id` in `old_album.artists`:
         * Remove `album_id` from `self.album_artists[alb_art_id]`.
         * If `self.album_artists[alb_art_id]` is empty, delete key.
         * Prune `alb_art_id` from `self.artists` if and only if `self.track_artists.get(alb_art_id)` is empty or absent.

---

## 5. Artist and Album Entity Conflict & Metadata Merge Policy

### 5.1 Duplicate Artist IDs in a Single Upsert
When an upsert payload supplies multiple instances of the same `ArtistId` (e.g., track artist and album artist sharing ID, or duplicate guest tag):
* **Resolution:** Deterministic deduplication via set unification before validation.
* **Rule:** If entity payloads differ in metadata, the first non-empty, richer record takes precedence; under no circumstances does duplicate submission generate duplicate index records or an error.

### 5.2 Non-Destructive Metadata Merge Policy
When an entity (`Album` or `Artist`) already exists in the index and an incoming upsert provides metadata for that ID, the index applies field-level non-destructive merging:

* **Album Merge Rules:**
  * **Title:** Retain existing unless incoming is longer/more specific and existing was synthetic/fallback.
  * **Release Year:** If existing is `None` and incoming is `Some(year)`, adopt `Some(year)`. If both are `Some` and differ, the incoming rescan metadata replaces existing (reflects updated file tag).
  * **Artwork URI:** If existing is `None` and incoming is `Some(uri)`, adopt `Some(uri)`. If both are `Some`, incoming replaces existing.
  * **Artists Set:** Form the union of existing and incoming artist IDs:
    $$\text{merged\_artists} = \text{existing.artists} \cup \text{incoming.artists}$$
    Never erase an existing artist association simply because a single rescan track omitted the album artist tag.
* **Artist Merge Rules:**
  * **Name:** Retain the non-empty, case-preserved display name.
  * **Never Overwrite with Incomplete Data:** A sparse artist record (e.g., derived solely from a minimal tag) cannot overwrite existing richer descriptive fields.

### 5.3 Track Artist vs. Album Artist Separation
* **Cardinality:** Tracks and Albums maintain completely distinct relation sets:
  * `track_artists: HashMap<ArtistId, BTreeSet<TrackId>>`
  * `album_artists: HashMap<ArtistId, BTreeSet<AlbumId>>`
* An artist credited only as an album artist (e.g., classical composer or compilation producer) never appears in `track_artists` unless explicitly credited on an individual track.
* An artist credited only as a guest performer on a track never appears in `album_artists`.

---

## 6. External Symlink & Discovery Path Identity Policy

### 6.1 Tripartite Path Architecture
To maintain strict alignment with Phase 2 without creating a competing path engine, `LibraryIndex` enforces three distinct path concepts:

```text
┌─────────────────────────────────────────────────────────────────────────────┐
│ 1. Discovery Path (discovered.original_path: PathBuf)                       │
│    Encountered OS traversal path. May be a symlink inside the scanned root. │
├─────────────────────────────────────────────────────────────────────────────┤
│ 2. Canonical Identity Path (TrackId == DiscoveredAudioFile::normalized_path)│
│    Normalized lexical canonical identity (RFC 3986 style, forward slashes). │
│    Used as primary TrackId key in self.tracks. May point OUTSIDE root.      │
├─────────────────────────────────────────────────────────────────────────────┤
│ 3. Original Source Path (track.file_path: PathBuf)                          │
│    Authoritative filesystem path retained for file opening and audio I/O.   │
└─────────────────────────────────────────────────────────────────────────────┘
```

### 6.2 Discovery Origin Tracking (`track_origins`)
When a symlink within root `/music/rock` targets external file `/nas/pool/track1.flac`:
1. `TrackId` is canonicalized to `/nas/pool/track1.flac`.
2. If reconciliation evaluated only whether `track.id` starts with `/music/rock`, the file would be erroneously removed or ignored.
3. **Solution:** `LibraryIndex` records discovery origins:
   ```rust
   track_origins: HashMap<TrackId, HashSet<String>>
   ```
4. When `/nas/pool/track1.flac` is discovered through `/music/rock`, `/music/rock` is registered in `track_origins[track_id]`.
5. Rescanning `/music/rock` knows with mathematical certainty that this track belongs to the rescan scope, even though its canonical ID lies outside.

### 6.3 Symlink Edge Cases & Deterministic Behaviors

| Scenario | System Behavior |
| :--- | :--- |
| **Symlink inside root pointing outside** | File is indexed under its canonical target `TrackId`. Scanned root is registered in `track_origins[track_id]`. Scoped reconciliation treats track as in-scope. |
| **Multiple symlinks pointing to same target** | Phase 2 deduplicates multiple encounters in one scan. `track_origins[track_id]` registers all discovering roots. Index stores exactly one `Track` entity. |
| **Symlink disappears during rescan** | Rescan of root does not discover the symlink. Scanned root is removed from `track_origins[track_id]`. If `track_origins[track_id]` becomes empty, track is removed. If other roots still reference it, track is preserved. |
| **Canonical target disappears (broken link)** | Discovery records non-fatal `DiscoveryIssueKind::EntryMetadataError`. Reconciliation marks track as Protected (unobserved/error), preventing accidental library deletion during transient drive disconnects. |
| **Two roots reference same target** | Both roots are present in `track_origins[track_id]`. Rescanning Root A updates Root A scope; track remains alive in index even if deleted from Root A, as Root B origin remains active. |

---

## 7. Transactional Reconciliation Design ($\text{Validate} \rightarrow \text{Plan} \rightarrow \text{Apply}$)

### 7.1 Architecture Trade-Off Analysis: Chosen Implementation Strategy

Two architectural strategies were evaluated for transactional safety:

| Criteria | Strategy A: Pure Infallible Apply | Strategy B: Staged Index + Atomic State Replacement (`std::mem::swap`) |
| :--- | :--- | :--- |
| **Mechanics** | Validate every planned step, then execute in-place mutation assuming zero errors can occur. | Clone current index state (or build staged mutated clone), execute plan against staged clone, swap on success. |
| **Failure Recovery** | Requires complex rollback transaction logs if an unexpected assertion or memory failure occurs mid-mutation. | 100% atomic: on error or panic during planning/staging, staged copy is dropped. Original index remains untouched. |
| **Memory Overhead** | Lower peak memory during reconciliation ($O(\Delta)$). | Transient memory overhead ($O(N)$ where $N$ is catalog size, bounded by available RAM). |
| **Correctness Guarantee** | High, but vulnerable to partial state if an unpredicted panic occurs. | Absolute transactional atomicity. Guaranteed zero partial corruption. |

* **Selected Strategy:** **Strategy B (Staged Index + Atomic State Replacement via `std::mem::swap`)**.
* Given that `LibraryIndex` is an in-memory catalog holding metadata (estimated less than 50 MB for 100,000 tracks), cloning the index map headers or staging mutations into an isolated transaction clone guarantees absolute transactional safety. If validation or planning fails, the staging index is dropped and the original catalog state is completely unchanged.

### 7.2 The 3-Phase Execution Pipeline

```text
                   Reconciliation Input:
      (root, DiscoveryResult, ExtractedPayloads, ExtractionFailures)
                               │
                               ▼
    ┌────────────────────────────────────────────────────────┐
    │ Phase 1: Pure Validation                               │
    │   • Check root directory string is valid and normalized│
    │   • Ensure discovery status != Aborted                 │
    │   • Reject if scope is malformed                       │
    └──────────────────────────┬─────────────────────────────┘
                               │ OK
                               ▼
    ┌────────────────────────────────────────────────────────┐
    │ Phase 2: Transactional Planning                        │
    │   • Clone active index into `staged: LibraryIndex`     │
    │   • Partition tracks into In-Scope vs Out-of-Scope:    │
    │       - Sub-path component check OR track_origins match│
    │   • Build Protected Set:                               │
    │       - Files under `inaccessible_directories`         │
    │       - Files listed in `discovery.issues`             │
    │       - Files in `extraction_failures`                 │
    │   • Determine Removals:                                │
    │       In-Scope AND NOT Discovered AND NOT Protected    │
    │   • Pre-validate all entity references for insertions  │
    └──────────────────────────┬─────────────────────────────┘
                               │ Validated Plan
                               ▼
    ┌────────────────────────────────────────────────────────┐
    │ Phase 3: Apply to Staged & Atomic Commit               │
    │   • Apply planned removals to `staged` (cascading)     │
    │   • Apply additions and updates to `staged`            │
    │   • Verify all 3 Invariants on `staged`                │
    │   • If ANY check fails: abort, drop `staged` (NO-OP)   │
    │   • Commit: `std::mem::swap(self, &mut staged)`        │
    │   • Return ReconciliationReport                        │
    └────────────────────────────────────────────────────────┘
```

### 7.3 Reconciliation Report

```rust
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ReconciliationReport {
    pub tracks_added: usize,
    pub tracks_updated: usize,
    pub tracks_removed: usize,
    pub tracks_preserved_unobserved: usize,
}
```

---

## 8. Substring Search & Browsing Contracts

### 8.1 Secondary Index Browsing APIs
All browsing functions return deterministic slices or vectors sorted by canonical primary keys:

* `tracks_by_artist(artist_id)`: Ordered by `title.to_lowercase()`, tie-broken by `TrackId`.
* `tracks_by_album(album_id)`: Ordered by `disc_number`, then `track_number`, then `TrackId`.
* `albums_by_artist(artist_id)`: Ordered by `release_year` (descending), then `title.to_lowercase()`, then `AlbumId`.

### 8.2 Substring Search Engine

```rust
pub fn search(&self, query: &str) -> Vec<&Track>
```

* **Query Preprocessing:** Trims whitespace. If trimmed query is empty, immediately returns `Vec::new()`.
* **Case-Insensitive Unicode Folding:** Employs standard Rust `str::to_lowercase()` for both query and indexed fields, adhering to Unicode character equivalence.
* **Matched Target Fields:** Matches if query occurs as a substring within:
  * `track.title`
  * Any performing `artist.name` associated with `track.artists`
  * Associated `album.title` (if track is linked to an album)
* **Deterministic Sort & Tie-Breaking:**
  * Matches are sorted primarily by `track.title.to_lowercase()`.
  * **Crucial Tie-Breaker:** Where titles differ only by case or are identical, ties are broken deterministically using `track.id.cmp(&other.id)`.
* **Complexity Bound:**
  $$O(N + R \log R)$$
  where $N$ is total indexed tracks and $R$ is the number of matching records ($R \le N$).

---

## 9. Comprehensive Phase 5 Test Matrix

The following test matrix extends and closes all verification areas required by architectural governance:

| Test Area | Target Verification | Invariant Verified |
| :--- | :--- | :--- |
| **Album Lifecycle: Final Track** | Insert single-track album; remove track; verify album entity is purged from `self.albums` and `self.album_tracks`. | Invariant 1 (Album Existence) |
| **Album Artist Lifecycle** | Album with artist where artist has no tracks; remove track from sibling album; album artist survives as long as album references it. | Invariant 2 (Artist Existence) |
| **Cascading Artist Pruning** | Artist attached to track and album; remove track (artist survives via album); remove album track (album purged, then artist purged). | Invariants 1 & 2 |
| **Reconciliation Atomicity** | Inject a referential validation failure into track #3 of 5 during rescan; verify original catalog is 100% untouched. | Transactional Atomicity |
| **Reconciliation Validation** | Pass upsert payload with mismatched `AlbumId` or missing `ArtistId`; verify returns `Err(LibraryIndexError)` and zero mutations occur. | Referential Integrity |
| **External Symlink Discovery** | Symlink in scanned root targeting file in outside folder is indexed; verify `track_origins` links root; track is queryable. | Path Identity Policy |
| **External Symlink Removal** | Remove external symlink from scanned root; rescan root; verify track is cleanly removed as its origin was revoked. | Origin Reaping |
| **Duplicate Artists in Payload** | Upsert with duplicate `ArtistId` entries in vector; verify deduplicated without error and secondary sets have size 1. | Conflict Policy |
| **Metadata Merge Richness** | Existing album has release year and cover; incoming track has same album ID but missing year; verify existing year is preserved. | Non-Destructive Merge |
| **Search Deterministic Tie-Breaker** | Two tracks titled `"SONG"` and `"song"` with distinct IDs; verify search returns deterministic order regardless of map hashing. | Deterministic Search |

---

## 10. Implementation Boundaries & Prohibitions

The following architectural constraints are strictly enforced for Phase 5:

* **No Disk or Persistent DB:** `LibraryIndex` is strictly in-memory (`std::collections::{HashMap, BTreeSet}`).
* **No Audio Playback Modifications:** Zero changes to `src/audio/`, `PlaybackController`, or real-time threads.
* **No Background File Watcher:** Scans are on-demand invocations triggered by explicit caller calls.
* **No External Crates:** Implementation must utilize existing dependencies (`std`, internal crates). No new dependencies in `Cargo.toml`.
* **Public Export Boundary:** Exported through `src/library/mod.rs` as:

```rust
pub use index::{
    LibraryIndex, LibraryIndexError, ReconciliationReport, UpsertTrackResult,
};
```