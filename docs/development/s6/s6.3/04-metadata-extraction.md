# SONAR — S6.3.2 Metadata Extraction & Tag Mapping Specification

## 1. Investigation Findings: Symphonia 0.5.4 Tag Exposure at Probe Time
* **Empirical Audit:** Ran probe-time inspection against WAV, FLAC, MP3, and OGG test fixtures. Symphonia exposes container metadata and pre-container metadata revisions via `probed.metadata` and `probed.format.metadata()` during container header demuxing without reading or decoding PCM audio packets.
* **Probe-time Tag Keys:** Symphonia maps container-specific metadata (ID3v2 text frames, Vorbis comments, RIFF INFO chunks) into standard `symphonia::core::meta::StandardTagKey` values.

---

## 2. Proposed `AudioTags` Schema Extension
In accordance with S6.3.2 requirements, we propose non-intrusively extending `AudioTags` in `src/decoder/metadata.rs`. All new fields are `Option<T>` with `#[derive(Default)]`, ensuring **100% backward compatibility** with all existing callers.

```rust
/// Metadata tags extracted from the audio file, if present.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct AudioTags {
    /// Track title (e.g. from TIT2 / TITLE).
    pub title: Option<String>,
    /// Track artist (e.g. from TPE1 / ARTIST).
    pub artist: Option<String>,
    /// Album title (e.g. from TALB / ALBUM).
    pub album: Option<String>,
    /// Album artist / Band / Primary credited artist (e.g. from TPE2 / ALBUMARTIST).
    pub album_artist: Option<String>,
    /// Track sequence number on disc (parsed integer).
    pub track_number: Option<u32>,
    /// Disc number for multi-disc releases (parsed integer).
    pub disc_number: Option<u32>,
    /// Music genre description (e.g. from TCON / GENRE).
    pub genre: Option<String>,
    /// Release or recording year (4-digit integer 1000..=9999).
    pub year: Option<u32>,
    /// Raw date string if provided (e.g. "2001-03-12" or "1997").
    pub raw_date: Option<String>,
}
```

---

## 3. Symphonia Tag Key Mapping Policy

| `StandardTagKey` Variant | Target `AudioTags` Field | Parsing & Normalization Rule |
| :--- | :--- | :--- |
| `TrackTitle` | `tags.title` | Trimmed non-empty string. First non-empty value preserved. |
| `Artist` | `tags.artist` | Trimmed non-empty string. |
| `Album` | `tags.album` | Trimmed non-empty string. |
| `AlbumArtist` | `tags.album_artist` | Trimmed non-empty string. |
| `TrackNumber` | `tags.track_number` | Parses numeric string (e.g., `"3"`, `"03"`, `"3/12"` -> `3`). Values of `0` rejected. |
| `DiscNumber` | `tags.disc_number` | Parses numeric string (e.g., `"1"`, `"01"`, `"1/2"` -> `1`). Values of `0` rejected. |
| `Genre` | `tags.genre` | Trimmed non-empty string (ID3 genre descriptions). |
| `Date` / `OriginalDate` / `ReleaseDate` | `tags.year`, `tags.raw_date` | Extracts leading 4-digit number (`1000..=9999`) as `year`; preserves full string in `raw_date`. |

---

## 4. Numeric & Date Parsing Invariants

* **No Inventions:** If a tag is missing, its field remains `None`. No heuristic fallback to file names occurs in `AudioTags` or the decoder layer (fallback to file stem is strictly an application/domain presentation choice).
* **Safe Integer Extraction:** Numeric strings containing composite values (like track `"04/14"`) extract the left-hand integer component `4` and safely ignore the denominator.
* **Year Validation:** Years outside the range `1000..=9999` are rejected as invalid, leaving `year: None`.

---

## 5. Subsystem Architecture (`src/library/metadata.rs`)

* `extract_file_metadata(path: &Path) -> Result<AudioFileMetadata, MetadataExtractionError>`:
  * Invokes `crate::decoder::inspect_file` (`format::probe_file_metadata`).
  * Measures total file size via `std::fs::metadata`.
  * Captures `sample_rate`, `channels`, `bit_depth`, `channel_layout`, `duration_seconds`, and all descriptive tags.
  * Zero PCM decoding occurs.
  * Per-file errors are returned as structured `MetadataExtractionError` variants.