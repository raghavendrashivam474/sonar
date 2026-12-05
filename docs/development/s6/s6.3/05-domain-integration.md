# SONAR — S6.3.4 Domain Integration Specification (Phase 4 Complete)

## 1. Domain Integration Architecture & Invariants

Phase 4 bridges `ExtractedFileMetadata` (composed of `DiscoveredAudioFile` and `AudioFileMetadata`) into strongly-typed SONAR domain entities (`Track`, `Artist`, `Album`), preparing the library subsystem for in-memory indexing (Phase 5).

```
ExtractedFileMetadata (Library)
├── discovered: DiscoveredAudioFile (normalized_path, original_path, format, size)
└── audio: AudioFileMetadata (track info, tags, duration)
│
├───► Track::from_extracted(&extracted) -> Track
│ ├── id: TrackId (derived from discovered.normalized_path)
│ ├── source: TrackSource::LocalFile (derived from discovered.original_path)
│ ├── title: AudioTags.title (fallback to discovered.original_path.file_stem())
│ ├── artists: Vec<ArtistId> (derived from AudioTags.artist ONLY)
│ ├── album: Option<AlbumId> (derived via Album::derive_id)
│ ├── duration: Option<Duration> (via safe_duration_from_secs_f64)
│ ├── track_number: Option<u32> (from AudioTags.track_number)
│ └── disc_number: Option<u32> (from AudioTags.disc_number)
│
├───► Album::from_extracted(&extracted) -> Option<Album>
│ ├── id: AlbumId (composite key: "{effective_artist}::{album_title}" or "{album_title}")
│ ├── title: AudioTags.album
│ ├── artists: Vec<ArtistId> (AudioTags.album_artist or AudioTags.artist)
│ └── release_year: Option<u32> (from AudioTags.year)
│
├───► Artist::from_extracted_track_artist(&extracted) -> Option<Artist>
│ └── id: ArtistId, name: AudioTags.artist
│
└───► Artist::from_extracted_album_artist(&extracted) -> Option<Artist>
└── id: ArtistId, name: AudioTags.album_artist
```


---

## 2. Core Architectural Safeguards & Identity Invariants

### 2.1 Separation of Track Identity from Playback Access Path
- **Location-Based Track Identity (`Track.id`):** Constructed exclusively from `extracted.discovered.normalized_path`. This guarantees stable, deterministic deduplication regardless of Windows drive letter casing, UNC share conventions, trailing slashes, or symbolic link resolution.
- **Filesystem Playback Access (`Track.source`):** Constructed exclusively from `extracted.discovered.original_path`. When `PlaybackCoordinator` loads a file into `PlaybackController`, it passes the original OS path, ensuring non-verbatim paths and platform-specific path structures are accepted directly by OS file APIs.

### 2.2 Album Identity & Collision Avoidance (`Album::derive_id`)
- **Problem:** If `AlbumId` is derived solely from the album title, unrelated releases by different artists with identical titles (e.g. *"Greatest Hits"*, *"Live"*, self-titled releases) will collide and merge into a single entity.
- **Solution:** `Album::derive_id(album_title, artist_name)` derives a deterministic composite identifier:
  - If artist is present and non-blank: `"{artist_name}::{album_title}"` (e.g., `"Queen::Greatest Hits"` vs `"Foo Fighters::Greatest Hits"`).
  - If no artist is present: `"{album_title}"`.
- The public `AlbumId(String)` type contract in `src/domain/identifiers.rs` is preserved 100% without modification.

### 2.3 Safe, Non-Panicking Duration Conversion (`safe_duration_from_secs_f64`)
- Standard library `Duration::from_secs_f64` panics if the input is `NaN`, negative, or exceeds `u64::MAX` seconds.
- `safe_duration_from_secs_f64` guards all conversions:
  - Validates `secs.is_finite()` and `secs >= 0.0`.
  - Uses `Duration::try_from_secs_f64(secs).ok()`.
  - Returns `None` for invalid, negative, infinite, `NaN`, or unrepresentable durations without panicking.

### 2.4 Strict Distinction Between Track Artist and Album Artist
- **Track Artist (`AudioTags.artist`):** Represents the credited performer of the track. Mapped to `Track.artists`.
- **Album Artist (`AudioTags.album_artist`):** Represents the release-level creator. Mapped to `Album.artists`.
- **Invariant:** `album_artist` **never** overwrites or injects into `Track.artists`. If a track is performed by a featured artist on a compilation, the track artist remains the performer.

### 2.5 Exclusion of Synthetic Domain Entities
- If a track lacks artist or album tags, `Track.artists` is empty (`Vec::new()`) and `Track.album` is `None`.
- `Album::from_extracted`, `Artist::from_extracted_track_artist`, and `Artist::from_extracted_album_artist` return `Ok(None)`.
- No synthetic `"Unknown Artist"` or `"Unknown Album"` records are inserted into domain data. Presentation and UI layers handle user-facing display placeholders independently.

### 2.6 Fallback Title Resolution
- If `AudioTags.title` is absent, empty, or whitespace-only, `Track::from_extracted` falls back to `discovered.original_path.file_stem()`.
- If the file stem is somehow empty or unparseable, falls back to `"Unknown Track"`.

---

## 3. Verification & Test Evidence

### 3.1 Unit & Integration Test Suite
- `src/domain/track.rs`: 6 unit tests covering identity/source separation, stem fallback, builder methods, metadata conversions, and the safe duration matrix.
- `src/domain/album.rs`: 8 unit tests covering album construction, collision avoidance across identical titles, and album artist extraction.
- `src/domain/artist.rs`: 5 unit tests covering artist construction, blank rejection, track artist extraction, and album artist extraction.
- `tests/domain_integration_tests.rs`: 9 integration tests covering:
  1. `test_track_identity_and_source_separation_preserves_os_path`
  2. `test_duplicate_metadata_with_distinct_paths_yields_distinct_track_ids`
  3. `test_album_identical_titles_different_artists_collision_avoidance`
  4. `test_album_artist_does_not_overwrite_track_artist`
  5. `test_missing_and_blank_metadata_produces_no_synthetic_entities`
  6. `test_filename_based_title_fallback_when_title_absent_or_whitespace`
  7. `test_track_and_disc_number_mapping_from_tags`
  8. `test_duration_validation_matrix_extremes_and_invalids`
  9. `test_domain_integration_from_real_audio_fixtures`

### 3.2 Verification Results
- `cargo fmt --all -- --check`: **0 diffs**
- `cargo clippy --all-targets --all-features -- -D warnings`: **0 warnings**
- `cargo test --all-targets --all-features`: **182 tests passed, 0 failed**
- `cargo test --no-default-features`: **163 tests passed, 0 failed**