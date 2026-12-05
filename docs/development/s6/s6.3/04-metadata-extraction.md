# SONAR — S6.3.3 Metadata Extraction & Tag Mapping Specification (Phase 3 Complete)

## 1. Subsystem Architecture & Boundary Separation

The metadata extraction subsystem bridges local filesystem discovery and container probing without introducing PCM decoding or coupling filesystem details into the audio decoder.
```
DiscoveredAudioFile (Library)
│
▼
extract_file_metadata(&discovered) ───► crate::decoder::inspect_file(path)
│ │
▼ ▼
ExtractedFileMetadata (Composite) <────── AudioFileMetadata (Decoder)
├── discovered: DiscoveredAudioFile ├── track: TrackInfo (sample_rate, channels, layout, bit_depth)
└── audio: AudioFileMetadata ├── tags: AudioTags (title, artist, album, album_artist, ...)
└── duration_seconds, total_frames
```

### 1.1 Invariants & Non-Negotiable Contracts
1. **Zero PCM Decoding:** Container probing demuxes only container headers, metadata revisions, and codec parameters. No PCM audio packets are decoded.
2. **Zero Field Duplication:** `ExtractedFileMetadata` uses **composition**—it wraps `DiscoveredAudioFile` and `AudioFileMetadata` directly. Accessors delegate to inner components without duplicate storage.
3. **Additive Decoder Schema:** `AudioTags` in `src/decoder/metadata.rs` is extended additively with optional fields (`album_artist`, `track_number`, `disc_number`, `genre`, `year`, `raw_date`). All fields derive `Default`. Existing public function signatures (`inspect_file`, `probe_file_metadata`) remain 100% unchanged.
4. **Structured Error Preservation:** `MetadataExtractionError::DecoderFailure { path, error }` retains full path and inner `DecoderError` context. `EmptyFile { path }` and `FilesystemError { path, reason }` classify failures cleanly.
5. **Deterministic Precedence:**
   - Pre-container metadata revisions (`probed.metadata`) are processed before container metadata revisions (`probed.format.metadata()`).
   - For all non-date tags: **First non-empty valid value wins**.
   - For date tags: **`Date` > `OriginalDate` > `ReleaseDate`**. If `Date` has an unparseable year, `OriginalDate` is inspected next.
   - String tags are trimmed of both ASCII whitespace and C-style null terminators (`\0`).

---

## 2. Strict Tag Parsing Rules

### 2.1 Numeric Parsing (`parse_tag_number`)
- **Accepted:**
  - Pure integer: `"3"`, `"03"`, `"12"`
  - Fraction notation: `"3/12"`, `"04/14"` (extracts left side `3` or `4`, validates right side consists purely of digits)
- **Rejected (returns `None`):**
  - Zero: `"0"`, `"00"`, `"0/12"`
  - Delimiters other than `/`: `"3-12"`, `"3_12"`
  - Non-numeric characters: `"track3"`, `"3a"`
  - Missing numerator or denominator: `"/12"`, `"3/"`
  - Multiple slashes: `"3/12/20"`

### 2.2 Date Parsing (`parse_tag_date`)
- **Supported Formats:**
  - `YYYY` (e.g. `"2001"`, `"1997"`)
  - `YYYY-MM` or `YYYY/MM` (e.g. `"2001-03"`)
  - `YYYY-MM-DD` or `YYYY/MM/DD` (e.g. `"2001-03-12"`)
  - ISO 8601 with timestamp: `"2001-03-12T15:30:00Z"`
  - 8-digit compact: `"20010312"`
- **Validation Rules:**
  - Year must fall within `1000..=9999`.
  - Month (if present) must fall within `1..=12`.
  - Day (if present) must fall within `1..=31`.
  - Unstructured freeform strings (e.g. `"Summer 2004"`, `"circa 1990"`) reject the year (`None`), but preserve the raw string in `raw_date`.

---

## 3. Technical Property Guarantees

- **`sample_rate` & `channels`:** Guaranteed `> 0` by `crate::decoder::inspect_file`. Probing fails with `DecoderError::InvalidStreamParameters` if missing or zero.
- **`bit_depth`:** Honest `Option<u32>`. Present for PCM/FLAC; `None` for lossy formats (MP3, Vorbis).
- **`channel_layout`:** `Some("Stereo")`, `Some("Mono")`, or `Some("N channels")`.
- **`duration_seconds` & `total_frames`:** Honest `Option<f64>` / `Option<u64>` depending on stream header presence.

---

## 4. Empirical Fixture Verification

- Existing fixtures (`sample.wav`, `sample.flac`, `sample.mp3`, `sample.ogg`) demux cleanly and verify stream parameters.
- Synthetic tagged WAV fixture with RIFF `INFO` chunks (`INAM`, `IART`) verifies Symphonia probe-time tag mapping.
- Dedicated unit and integration tests cover all boundary conditions and invalid input matrices.