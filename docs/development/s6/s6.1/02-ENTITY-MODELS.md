# SONAR — S6.1 Core Music Entity Models Specification

**Sprint:** S6.1 — Domain Models & Queue Foundation  
**Module:** `src/domain` (`track.rs`, `artist.rs`, `album.rs`, `playlist.rs`)  

---

## 1. Domain Entities & Invariants

### 1.1 `Track`
- **Fields**:
  - `id: TrackId` — Unique domain identity.
  - `title: String` — Validated non-empty display title.
  - `artists: Vec<ArtistId>` — Zero or more credited artists.
  - `album: Option<AlbumId>` — Associated album release.
  - `duration: Option<Duration>` — Audio duration.
  - `track_number: Option<u32>` / `disc_number: Option<u32>` — Ordering metadata.
  - `source: TrackSource` — Agnostic audio descriptor (`LocalFile { path }` or `Provider { provider_id, uri }`).
- **Adapter**: `Track::from_metadata(&AudioFileMetadata)` constructs domain `Track` from low-level probed file tags.

### 1.2 `Artist`
- **Fields**: `id: ArtistId`, `name: String`, `biography: Option<String>`.
- **Invariant**: Multiple artists can exist with identical display names without colliding identities.

### 1.3 `Album`
- **Fields**: `id: AlbumId`, `title: String`, `artists: Vec<ArtistId>`, `release_year: Option<u32>`, `artwork_uri: Option<String>`.

### 1.4 `Playlist`
- **Fields**: `id: PlaylistId`, `name: String`, `tracks: Vec<TrackId>`.
- **Semantics**: Preserves user-defined deterministic track ordering; duplicate tracks are permitted.