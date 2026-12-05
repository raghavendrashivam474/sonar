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
    if let Some(pre_meta) = probed.metadata.get() {
        if let Some(rev) = pre_meta.current() {
            extract_tags_from_revision(rev, &mut tags);
        }
    }
    {
        let container_meta = probed.format.metadata();
        if let Some(rev) = container_meta.current() {
            extract_tags_from_revision(rev, &mut tags);
        }
    }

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

fn extract_tags_from_revision(rev: &MetadataRevision, tags: &mut AudioTags) {
    for tag in rev.tags() {
        match tag.std_key {
            Some(StandardTagKey::TrackTitle) if tags.title.is_none() => {
                let val = tag.value.to_string();
                if !val.trim().is_empty() {
                    tags.title = Some(val);
                }
            }
            Some(StandardTagKey::Artist) if tags.artist.is_none() => {
                let val = tag.value.to_string();
                if !val.trim().is_empty() {
                    tags.artist = Some(val);
                }
            }
            Some(StandardTagKey::Album) if tags.album.is_none() => {
                let val = tag.value.to_string();
                if !val.trim().is_empty() {
                    tags.album = Some(val);
                }
            }
            _ => {}
        }
    }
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
mod tag_audit_tests {
    //! Empirical audit of Symphonia tag exposure at probe time (S6.3.2 investigation).
    //! Test-only addition: no public AudioTags or decoder contract changes.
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
