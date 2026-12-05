# SONAR — S6.3 Baseline & Capability Audit

### 1. Verification Baseline
- **Commit:** `de4be5c722de27381e55637999e66e12ce2c442f`
- **Tag:** `v-0.0.6.2`
- **Working Tree:** Clean
- **Tests Passing:** 129 Rust tests passing across unit, integration, and CLI suites.

### 2. Audio Decoding & Metadata Capabilities
- **Current Symphonia Features:** `wav`, `pcm`, `mp3`, `flac`, `ogg`, `vorbis` (`version = "=0.5.4"`).
- **Probing Infrastructure:** `crate::decoder::inspect_file` (`format::probe_file_metadata`) reads headers and initial metadata packets without decoding full audio streams.
- **Header Sniffing:** `src/decoder/source.rs` recognizes WAV (`RIFF`/`RF64`), FLAC (`fLaC`), OGG (`OggS`), and MP3 (`ID3` or sync frame `0xFF, 0xE0..`).
- **Tag Extraction:** Symphonia revisions currently map `StandardTagKey::TrackTitle`, `StandardTagKey::Artist`, and `StandardTagKey::Album`. Can be augmented non-intrusively to extract track number, genre, and release year from standard keys.

### 3. Domain Model Inventory
- `Track`: Holds `id: TrackId`, `title: String`, `artists: Vec<ArtistId>`, `album: Option<AlbumId>`, `duration: Option<Duration>`, `track_number: Option<u32>`, `disc_number: Option<u32>`, `source: TrackSource::LocalFile`.
- `Track::from_metadata(&AudioFileMetadata)` already exists and cleanly populates domain attributes.
- `Artist` and `Album`: Model relationships using validated `ArtistId` and `AlbumId`.

### 4. Dependency Evaluation
- **Zero New Dependencies Required:** All scanning, file inspection, path canonicalization, and indexing can be achieved using the Rust standard library (`std::fs`, `std::path`, `std::collections`) and the existing Symphonia decoder module. No external crates (`walkdir`, `id3`, `lofty`, etc.) are needed.
