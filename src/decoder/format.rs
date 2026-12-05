//! # SONAR — Container Probing & Audio Track Identification
//!
//! Probes media streams using Symphonia, applies SONAR's deterministic track
//! selection policy, validates stream parameters, and extracts optional
//! metadata without leaking third-party types outside the decoder module.

use crate::decoder::error::DecoderError;
use crate::decoder::metadata::{AudioFileMetadata, AudioTags, CodecType, ContainerType, TrackInfo};
use crate::decoder::source::{open_audio_source, OpenedSource};
use std::path::Path;
use symphonia::core::codecs::{
    CodecParameters, CodecType as SymphoniaCodecType, Decoder, DecoderOptions, CODEC_TYPE_FLAC,
    CODEC_TYPE_MP1, CODEC_TYPE_MP2, CODEC_TYPE_MP3, CODEC_TYPE_NULL, CODEC_TYPE_PCM_ALAW,
    CODEC_TYPE_PCM_F32BE, CODEC_TYPE_PCM_F32LE, CODEC_TYPE_PCM_F64BE, CODEC_TYPE_PCM_F64LE,
    CODEC_TYPE_PCM_MULAW, CODEC_TYPE_PCM_S16BE, CODEC_TYPE_PCM_S16LE, CODEC_TYPE_PCM_S24BE,
    CODEC_TYPE_PCM_S24LE, CODEC_TYPE_PCM_S32BE, CODEC_TYPE_PCM_S32LE, CODEC_TYPE_PCM_S8,
    CODEC_TYPE_PCM_U16BE, CODEC_TYPE_PCM_U16LE, CODEC_TYPE_PCM_U24BE, CODEC_TYPE_PCM_U24LE,
    CODEC_TYPE_PCM_U32BE, CODEC_TYPE_PCM_U32LE, CODEC_TYPE_PCM_U8, CODEC_TYPE_VORBIS,
};
use symphonia::core::errors::Error as SymphoniaError;
use symphonia::core::formats::{FormatOptions, FormatReader};
use symphonia::core::meta::{MetadataOptions, MetadataRevision, StandardTagKey};
use symphonia::default::{get_codecs, get_probe};

/// Internal probed session holding the active format reader, initialized codec
/// decoder, selected track ID, and extracted file metadata.
pub(crate) struct ProbedTrackSession {
    pub reader: Box<dyn FormatReader>,
    pub decoder: Box<dyn Decoder>,
    pub track_id: u32,
    pub metadata: AudioFileMetadata,
}

/// Opens and probes an audio file, returning its [`AudioFileMetadata`].
///
/// This function verifies that the container can be demuxed, a valid audio
/// track exists, stream parameters are valid, and a decoder can be initialized
/// for the track's codec.
pub fn probe_file_metadata(path: &Path) -> Result<AudioFileMetadata, DecoderError> {
    let session = open_and_probe(path)?;
    Ok(session.metadata)
}

/// Opens a file, probes its container, selects the first supported audio track,
/// initializes the corresponding Symphonia decoder, and extracts metadata.
pub(crate) fn open_and_probe(path: &Path) -> Result<ProbedTrackSession, DecoderError> {
    let opened = open_audio_source(path)?;
    probe_opened_source(opened)
}

pub(crate) fn probe_opened_source(
    opened: OpenedSource,
) -> Result<ProbedTrackSession, DecoderError> {
    let format_opts = FormatOptions {
        enable_gapless: true,
        ..FormatOptions::default()
    };
    let metadata_opts = MetadataOptions::default();

    let mut probed = get_probe()
        .format(&opened.hint, opened.stream, &format_opts, &metadata_opts)
        .map_err(|e| map_probe_error(e, &opened.file_path))?;

    // Extract tags from both probed pre-container metadata and container metadata
    let mut tags = AudioTags::default();
    let mut raw_dates = RawDateCandidates::default();

    if let Some(pre_meta) = probed.metadata.get() {
        if let Some(rev) = pre_meta.current() {
            extract_tags_from_revision(rev, &mut tags, &mut raw_dates);
        }
    }

    {
        let container_meta = probed.format.metadata();
        if let Some(rev) = container_meta.current() {
            extract_tags_from_revision(rev, &mut tags, &mut raw_dates);
        }
    }

    finalize_date_tags(&mut tags, &raw_dates);

    // Deterministic Track Selection Policy:
    // 1. Filter out tracks with CODEC_TYPE_NULL.
    // 2. If no non-null tracks exist, return NoAudioTrack.
    // 3. Select the first track whose codec is supported by SONAR.
    // 4. If non-null tracks exist but none have a supported codec, return UnsupportedCodec.
    let tracks = probed.format.tracks();
    let mut saw_non_null_track = false;
    let mut first_unsupported_codec: Option<SymphoniaCodecType> = None;
    let mut selected: Option<(usize, u32, CodecType, CodecParameters)> = None;

    for (idx, track) in tracks.iter().enumerate() {
        let codec_id = track.codec_params.codec;
        if codec_id == CODEC_TYPE_NULL {
            continue;
        }
        saw_non_null_track = true;

        match classify_codec(codec_id) {
            Some(app_codec) => {
                selected = Some((idx, track.id, app_codec, track.codec_params.clone()));
                break;
            }
            None => {
                if first_unsupported_codec.is_none() {
                    first_unsupported_codec = Some(codec_id);
                }
            }
        }
    }

    if !saw_non_null_track {
        return Err(DecoderError::NoAudioTrack);
    }

    let (track_index, track_id, codec_type, codec_params) = match selected {
        Some(sel) => sel,
        None => {
            let code_desc =
                first_unsupported_codec.map_or_else(|| "unknown".to_string(), |c| format!("{c:?}"));
            return Err(DecoderError::UnsupportedCodec(code_desc));
        }
    };

    // Validate required stream parameters (sample rate and channel count)
    let sample_rate = codec_params.sample_rate.ok_or_else(|| {
        DecoderError::InvalidStreamParameters("Stream is missing sample rate".into())
    })?;

    if sample_rate == 0 {
        return Err(DecoderError::InvalidStreamParameters(
            "Stream reported sample rate of 0 Hz".into(),
        ));
    }

    let channels_u16 = match codec_params.channels {
        Some(ch) => {
            let count = ch.count();
            if count == 0 || count > u16::MAX as usize {
                return Err(DecoderError::InvalidStreamParameters(format!(
                    "Invalid channel count: {count}"
                )));
            }
            count as u16
        }
        None => {
            return Err(DecoderError::InvalidStreamParameters(
                "Stream is missing channel configuration".into(),
            ));
        }
    };

    let channel_layout = Some(describe_channel_layout(channels_u16));
    let bit_depth = codec_params.bits_per_sample;
    let total_frames = codec_params.n_frames;
    let duration_seconds = compute_duration(&codec_params, sample_rate);

    // Verify that the codec decoder can actually be instantiated
    let decoder = get_codecs()
        .make(&codec_params, &DecoderOptions::default())
        .map_err(|e| match e {
            SymphoniaError::Unsupported(msg) => DecoderError::UnsupportedCodec(msg.to_string()),
            other => DecoderError::DecoderInitFailed(other.to_string()),
        })?;

    let container = resolve_container_type(opened.sniffed_container, &codec_type);

    let metadata = AudioFileMetadata {
        file_path: opened.file_path,
        container,
        track: TrackInfo {
            track_index,
            codec: codec_type,
            sample_rate,
            channels: channels_u16,
            bit_depth,
            channel_layout,
        },
        tags,
        duration_seconds,
        total_frames,
    };

    Ok(ProbedTrackSession {
        reader: probed.format,
        decoder,
        track_id,
        metadata,
    })
}

/// Maps a Symphonia codec identifier to SONAR's [`CodecType`] if supported.
#[must_use]
pub fn classify_codec(codec: SymphoniaCodecType) -> Option<CodecType> {
    if is_pcm_codec(codec) {
        Some(CodecType::Pcm)
    } else if codec == CODEC_TYPE_FLAC {
        Some(CodecType::Flac)
    } else if codec == CODEC_TYPE_MP3 || codec == CODEC_TYPE_MP2 || codec == CODEC_TYPE_MP1 {
        Some(CodecType::Mp3)
    } else if codec == CODEC_TYPE_VORBIS {
        Some(CodecType::Vorbis)
    } else {
        None
    }
}

fn is_pcm_codec(codec: SymphoniaCodecType) -> bool {
    matches!(
        codec,
        CODEC_TYPE_PCM_S8
            | CODEC_TYPE_PCM_S16LE
            | CODEC_TYPE_PCM_S16BE
            | CODEC_TYPE_PCM_S24LE
            | CODEC_TYPE_PCM_S24BE
            | CODEC_TYPE_PCM_S32LE
            | CODEC_TYPE_PCM_S32BE
            | CODEC_TYPE_PCM_U8
            | CODEC_TYPE_PCM_U16LE
            | CODEC_TYPE_PCM_U16BE
            | CODEC_TYPE_PCM_U24LE
            | CODEC_TYPE_PCM_U24BE
            | CODEC_TYPE_PCM_U32LE
            | CODEC_TYPE_PCM_U32BE
            | CODEC_TYPE_PCM_F32LE
            | CODEC_TYPE_PCM_F32BE
            | CODEC_TYPE_PCM_F64LE
            | CODEC_TYPE_PCM_F64BE
            | CODEC_TYPE_PCM_ALAW
            | CODEC_TYPE_PCM_MULAW
    )
}

/// Resolves the container format from magic-byte sniffing and the active codec.
fn resolve_container_type(sniffed: Option<ContainerType>, codec: &CodecType) -> ContainerType {
    match sniffed {
        Some(ContainerType::Mp3) if *codec == CodecType::Flac => ContainerType::Flac,
        Some(c) => c,
        None => match codec {
            CodecType::Pcm => ContainerType::Wav,
            CodecType::Flac => ContainerType::Flac,
            CodecType::Mp3 => ContainerType::Mp3,
            CodecType::Vorbis => ContainerType::Ogg,
            CodecType::Unknown(name) => ContainerType::Unknown(name.clone()),
        },
    }
}

fn describe_channel_layout(channels: u16) -> String {
    match channels {
        1 => "Mono".to_string(),
        2 => "Stereo".to_string(),
        n => format!("{n} channels"),
    }
}

fn compute_duration(params: &CodecParameters, sample_rate: u32) -> Option<f64> {
    let n_frames = params.n_frames?;
    if let Some(tb) = params.time_base {
        let time = tb.calc_time(n_frames);
        Some(time.seconds as f64 + time.frac)
    } else if sample_rate > 0 {
        Some(n_frames as f64 / f64::from(sample_rate))
    } else {
        None
    }
}

/// Holds raw date candidates collected during revision traversal to resolve
/// deterministic date precedence (Date > OriginalDate > ReleaseDate).
#[derive(Default)]
struct RawDateCandidates {
    date: Option<String>,
    original_date: Option<String>,
    release_date: Option<String>,
}

fn extract_tags_from_revision(
    rev: &MetadataRevision,
    tags: &mut AudioTags,
    dates: &mut RawDateCandidates,
) {
    for tag in rev.tags() {
        let val_str = tag.value.to_string();
        let trimmed = val_str.trim_matches(|c: char| c.is_whitespace() || c == '\0');
        if trimmed.is_empty() {
            continue;
        }

        match tag.std_key {
            Some(StandardTagKey::TrackTitle) if tags.title.is_none() => {
                tags.title = Some(trimmed.to_string());
            }
            Some(StandardTagKey::Artist) if tags.artist.is_none() => {
                tags.artist = Some(trimmed.to_string());
            }
            Some(StandardTagKey::Album) if tags.album.is_none() => {
                tags.album = Some(trimmed.to_string());
            }
            Some(StandardTagKey::AlbumArtist) if tags.album_artist.is_none() => {
                tags.album_artist = Some(trimmed.to_string());
            }
            Some(StandardTagKey::TrackNumber) if tags.track_number.is_none() => {
                tags.track_number = parse_tag_number(trimmed);
            }
            Some(StandardTagKey::DiscNumber) if tags.disc_number.is_none() => {
                tags.disc_number = parse_tag_number(trimmed);
            }
            Some(StandardTagKey::Genre) if tags.genre.is_none() => {
                tags.genre = Some(trimmed.to_string());
            }
            Some(StandardTagKey::Date) if dates.date.is_none() => {
                dates.date = Some(trimmed.to_string());
            }
            Some(StandardTagKey::OriginalDate) if dates.original_date.is_none() => {
                dates.original_date = Some(trimmed.to_string());
            }
            Some(StandardTagKey::ReleaseDate) if dates.release_date.is_none() => {
                dates.release_date = Some(trimmed.to_string());
            }
            _ => {}
        }
    }
}

/// Resolves deterministic date precedence across candidate date tags:
/// Date > OriginalDate > ReleaseDate.
fn finalize_date_tags(tags: &mut AudioTags, dates: &RawDateCandidates) {
    let candidates = [
        dates.date.as_deref(),
        dates.original_date.as_deref(),
        dates.release_date.as_deref(),
    ];

    for raw in candidates.into_iter().flatten() {
        let (parsed_year, raw_str) = parse_tag_date(raw);
        if tags.raw_date.is_none() {
            tags.raw_date = raw_str;
        }
        if tags.year.is_none() && parsed_year.is_some() {
            tags.year = parsed_year;
            break;
        }
    }
}

/// Parses a track or disc number tag with strict validation.
///
/// Accepted formats:
/// - Pure integer: `"3"`, `"03"`, `"12"`
/// - Track/Total fraction: `"3/12"`, `"04/14"` (extracts left side)
///
/// Rejected formats (returns `None`):
/// - Zero: `"0"`, `"00"`, `"0/12"`
/// - Hyphen-separated or other delimiters: `"3-12"`, `"3_12"`
/// - Non-numeric characters: `"track3"`, `"3a"`
/// - Missing numerator: `"/12"`
/// - Multiple slashes: `"3/12/20"`
#[must_use]
pub fn parse_tag_number(raw: &str) -> Option<u32> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }

    if let Some((left, right)) = trimmed.split_once('/') {
        let left = left.trim();
        let right = right.trim();
        if left.is_empty() || right.is_empty() || right.contains('/') {
            return None;
        }
        if !right.chars().all(|c| c.is_ascii_digit()) {
            return None;
        }
        if !left.chars().all(|c| c.is_ascii_digit()) {
            return None;
        }
        let num: u32 = left.parse().ok()?;
        if num == 0 {
            return None;
        }
        Some(num)
    } else {
        if !trimmed.chars().all(|c| c.is_ascii_digit()) {
            return None;
        }
        let num: u32 = trimmed.parse().ok()?;
        if num == 0 {
            return None;
        }
        Some(num)
    }
}

/// Parses a release date tag with strict format validation.
///
/// Supported formats:
/// - `YYYY` (e.g. `"2001"`, `"1997"`)
/// - `YYYY-MM` or `YYYY/MM` (e.g. `"2001-03"`)
/// - `YYYY-MM-DD` or `YYYY/MM/DD` (e.g. `"2001-03-12"`)
/// - ISO 8601 with time (e.g. `"2001-03-12T00:00:00"`)
/// - `YYYYMMDD` (8-digit compact)
///
/// Year must be within `1000..=9999`. Month (if present) must be `1..=12`. Day (if present) must be `1..=31`.
/// Preserves the trimmed string in `raw_date` regardless of whether `year` could be parsed.
#[must_use]
pub fn parse_tag_date(raw: &str) -> (Option<u32>, Option<String>) {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return (None, None);
    }
    let raw_date = Some(trimmed.to_string());

    let date_part = if let Some((date_only, _)) = trimmed.split_once('T') {
        date_only.trim()
    } else {
        trimmed
    };

    let sep = if date_part.contains('-') {
        Some('-')
    } else if date_part.contains('/') {
        Some('/')
    } else {
        None
    };

    if let Some(s) = sep {
        let parts: Vec<&str> = date_part.split(s).map(|p| p.trim()).collect();
        if parts.is_empty() || parts.len() > 3 {
            return (None, raw_date);
        }
        let year_str = parts[0];
        if year_str.len() != 4 || !year_str.chars().all(|c| c.is_ascii_digit()) {
            return (None, raw_date);
        }
        let year: u32 = match year_str.parse() {
            Ok(y) if (1000..=9999).contains(&y) => y,
            _ => return (None, raw_date),
        };
        if parts.len() >= 2 {
            let month_str = parts[1];
            if month_str.len() > 2 || !month_str.chars().all(|c| c.is_ascii_digit()) {
                return (None, raw_date);
            }
            if let Ok(m) = month_str.parse::<u32>() {
                if !(1..=12).contains(&m) {
                    return (None, raw_date);
                }
            } else {
                return (None, raw_date);
            }
        }
        if parts.len() == 3 {
            let day_str = parts[2];
            if day_str.len() > 2 || !day_str.chars().all(|c| c.is_ascii_digit()) {
                return (None, raw_date);
            }
            if let Ok(d) = day_str.parse::<u32>() {
                if !(1..=31).contains(&d) {
                    return (None, raw_date);
                }
            } else {
                return (None, raw_date);
            }
        }
        return (Some(year), raw_date);
    }

    if date_part.len() == 4 && date_part.chars().all(|c| c.is_ascii_digit()) {
        if let Ok(year) = date_part.parse::<u32>() {
            if (1000..=9999).contains(&year) {
                return (Some(year), raw_date);
            }
        }
    } else if date_part.len() == 8 && date_part.chars().all(|c| c.is_ascii_digit()) {
        let year_str = &date_part[0..4];
        let month_str = &date_part[4..6];
        let day_str = &date_part[6..8];
        if let (Ok(y), Ok(m), Ok(d)) = (
            year_str.parse::<u32>(),
            month_str.parse::<u32>(),
            day_str.parse::<u32>(),
        ) {
            if (1000..=9999).contains(&y) && (1..=12).contains(&m) && (1..=31).contains(&d) {
                return (Some(y), raw_date);
            }
        }
    }

    (None, raw_date)
}

fn map_probe_error(err: SymphoniaError, file_path: &str) -> DecoderError {
    match err {
        SymphoniaError::Unsupported(msg) => {
            DecoderError::UnsupportedContainer(format!("{file_path} ({msg})"))
        }
        SymphoniaError::IoError(io_err) => {
            if io_err.kind() == std::io::ErrorKind::UnexpectedEof {
                DecoderError::TruncatedInput(format!(
                    "{file_path}: unexpected end of file while probing container"
                ))
            } else {
                DecoderError::IoError(format!("{file_path}: {io_err}"))
            }
        }
        SymphoniaError::DecodeError(msg) => {
            DecoderError::CorruptedPacket(format!("{file_path}: {msg}"))
        }
        SymphoniaError::ResetRequired => DecoderError::ResetRequired,
        SymphoniaError::SeekError(_) | SymphoniaError::LimitError(_) => {
            DecoderError::InvalidStreamParameters(format!("{file_path}: {err}"))
        }
    }
}

#[cfg(test)]
mod tag_parser_tests {
    use super::*;

    #[test]
    fn test_parse_tag_number_valid() {
        assert_eq!(parse_tag_number("3"), Some(3));
        assert_eq!(parse_tag_number("03"), Some(3));
        assert_eq!(parse_tag_number("12"), Some(12));
        assert_eq!(parse_tag_number("3/12"), Some(3));
        assert_eq!(parse_tag_number("04/14"), Some(4));
        assert_eq!(parse_tag_number("  7 / 20  "), Some(7));
    }

    #[test]
    fn test_parse_tag_number_rejected_malformed() {
        assert_eq!(parse_tag_number(""), None);
        assert_eq!(parse_tag_number("   "), None);
        assert_eq!(parse_tag_number("0"), None);
        assert_eq!(parse_tag_number("00"), None);
        assert_eq!(parse_tag_number("0/12"), None);
        assert_eq!(parse_tag_number("-1"), None);
        assert_eq!(parse_tag_number("3-12"), None);
        assert_eq!(parse_tag_number("3_12"), None);
        assert_eq!(parse_tag_number("track3"), None);
        assert_eq!(parse_tag_number("3a"), None);
        assert_eq!(parse_tag_number("/12"), None);
        assert_eq!(parse_tag_number("3/"), None);
        assert_eq!(parse_tag_number("3/12/20"), None);
        assert_eq!(parse_tag_number("3/abc"), None);
    }

    #[test]
    fn test_parse_tag_date_valid() {
        assert_eq!(
            parse_tag_date("2001"),
            (Some(2001), Some("2001".to_string()))
        );
        assert_eq!(
            parse_tag_date("1997-05"),
            (Some(1997), Some("1997-05".to_string()))
        );
        assert_eq!(
            parse_tag_date("2024-03-12"),
            (Some(2024), Some("2024-03-12".to_string()))
        );
        assert_eq!(
            parse_tag_date("2024/03/12"),
            (Some(2024), Some("2024/03/12".to_string()))
        );
        assert_eq!(
            parse_tag_date("20240312"),
            (Some(2024), Some("20240312".to_string()))
        );
        assert_eq!(
            parse_tag_date("2021-12-01T15:30:00Z"),
            (Some(2021), Some("2021-12-01T15:30:00Z".to_string()))
        );
    }

    #[test]
    fn test_parse_tag_date_rejected_and_raw_preserved() {
        assert_eq!(parse_tag_date(""), (None, None));
        assert_eq!(parse_tag_date("   "), (None, None));
        assert_eq!(parse_tag_date("999"), (None, Some("999".to_string())));
        assert_eq!(parse_tag_date("10000"), (None, Some("10000".to_string())));
        assert_eq!(
            parse_tag_date("2024-13-01"),
            (None, Some("2024-13-01".to_string()))
        );
        assert_eq!(
            parse_tag_date("2024-00-01"),
            (None, Some("2024-00-01".to_string()))
        );
        assert_eq!(
            parse_tag_date("2024-05-32"),
            (None, Some("2024-05-32".to_string()))
        );
        assert_eq!(
            parse_tag_date("circa 1990"),
            (None, Some("circa 1990".to_string()))
        );
        assert_eq!(
            parse_tag_date("Summer 2004"),
            (None, Some("Summer 2004".to_string()))
        );
        assert_eq!(
            parse_tag_date("not-a-date"),
            (None, Some("not-a-date".to_string()))
        );
    }

    #[test]
    fn test_date_precedence_resolution() {
        let mut tags = AudioTags::default();
        let dates = RawDateCandidates {
            date: Some("2005-01-01".to_string()),
            original_date: Some("2000-01-01".to_string()),
            release_date: Some("2010-01-01".to_string()),
        };
        finalize_date_tags(&mut tags, &dates);
        assert_eq!(tags.year, Some(2005));
        assert_eq!(tags.raw_date.as_deref(), Some("2005-01-01"));

        let mut tags2 = AudioTags::default();
        let dates2 = RawDateCandidates {
            date: Some("invalid-date".to_string()),
            original_date: Some("1998-06-15".to_string()),
            release_date: Some("2010-01-01".to_string()),
        };
        finalize_date_tags(&mut tags2, &dates2);
        assert_eq!(tags2.year, Some(1998));
        assert_eq!(tags2.raw_date.as_deref(), Some("invalid-date"));
    }
}

#[cfg(test)]
mod tag_audit_tests {
    //! Empirical audit of Symphonia tag exposure at probe time (S6.3.2 investigation).
    use super::*;
    use std::path::PathBuf;

    fn dump_fixture_tags(file_name: &str) {
        let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("tests")
            .join("fixtures")
            .join(file_name);
        assert!(path.exists(), "fixture missing: {}", path.display());
        let opened = open_audio_source(&path).expect("fixture should open");
        let mut probed = get_probe()
            .format(
                &opened.hint,
                opened.stream,
                &FormatOptions::default(),
                &MetadataOptions::default(),
            )
            .expect("fixture should probe");

        println!("=== {file_name} (probe-time tag exposure) ===");
        let mut tag_count = 0usize;
        if let Some(pre_meta) = probed.metadata.get() {
            if let Some(rev) = pre_meta.current() {
                for tag in rev.tags() {
                    println!(
                        "  [pre-container] std_key={:?} value={:?}",
                        tag.std_key, tag.value
                    );
                    tag_count += 1;
                }
            }
        }

        let container_meta = probed.format.metadata();
        if let Some(rev) = container_meta.current() {
            for tag in rev.tags() {
                println!(
                    "  [container] std_key={:?} value={:?}",
                    tag.std_key, tag.value
                );
                tag_count += 1;
            }
        }
        if tag_count == 0 {
            println!("  (no tags exposed at probe time)");
        } else {
            println!("  total tags exposed at probe time: {tag_count}");
        }
    }

    #[test]
    fn test_audit_fixture_tag_exposure() {
        dump_fixture_tags("sample.wav");
        dump_fixture_tags("sample.flac");
        dump_fixture_tags("sample.mp3");
        dump_fixture_tags("sample.ogg");
    }
}
