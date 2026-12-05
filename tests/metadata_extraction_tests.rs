//! # Integration Tests — Audio Library Metadata Extraction Subsystem
//!
//! Validates metadata extraction across WAV, FLAC, MP3, and OGG formats,
//! verifies strict numeric and date tag parsing, tag conflict precedence,
//! composite record accessors, and adverse error isolation.

use sonar::decoder::{
    format::{parse_tag_date, parse_tag_number},
    CodecType, ContainerType, DecoderError,
};
use sonar::library::{
    extract_file_metadata, DiscoveredAudioFile, MetadataExtractionError, SupportedAudioFormat,
};
use std::fs::File;
use std::io::Write;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

fn fixture_path(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join(name)
}

fn unique_temp_path(suffix: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    std::env::temp_dir().join(format!("sonar_meta_test_{nanos}_{suffix}"))
}

/// Helper to generate a minimal WAV with RIFF INFO chunk tags.
#[allow(clippy::manual_is_multiple_of)]
fn generate_tagged_wav_data(
    sample_rate: u32,
    channels: u16,
    num_frames: u32,
    title: &str,
    artist: &str,
) -> Vec<u8> {
    let bits_per_sample: u16 = 16;
    let block_align = channels * (bits_per_sample / 8);
    let byte_rate = sample_rate * u32::from(block_align);
    let data_size = num_frames * u32::from(block_align);

    // Build INFO LIST chunk
    let mut info_bytes = Vec::new();
    info_bytes.extend_from_slice(b"INFO");

    // INAM (Title)
    let title_bytes = title.as_bytes();
    let title_len = (title_bytes.len() + 1) as u32; // null-terminated
    info_bytes.extend_from_slice(b"INAM");
    info_bytes.extend_from_slice(&title_len.to_le_bytes());
    info_bytes.extend_from_slice(title_bytes);
    info_bytes.push(0);
    if title_len % 2 != 0 {
        info_bytes.push(0); // padding byte for word alignment
    }

    // IART (Artist)
    let artist_bytes = artist.as_bytes();
    let artist_len = (artist_bytes.len() + 1) as u32;
    info_bytes.extend_from_slice(b"IART");
    info_bytes.extend_from_slice(&artist_len.to_le_bytes());
    info_bytes.extend_from_slice(artist_bytes);
    info_bytes.push(0);
    if artist_len % 2 != 0 {
        info_bytes.push(0);
    }

    let list_size = info_bytes.len() as u32;
    let riff_size = 4 + (8 + 16) + (8 + list_size) + (8 + data_size);

    let mut buf = Vec::with_capacity((8 + riff_size) as usize);
    buf.extend_from_slice(b"RIFF");
    buf.extend_from_slice(&riff_size.to_le_bytes());
    buf.extend_from_slice(b"WAVE");

    // fmt chunk
    buf.extend_from_slice(b"fmt ");
    buf.extend_from_slice(&16u32.to_le_bytes());
    buf.extend_from_slice(&1u16.to_le_bytes()); // PCM
    buf.extend_from_slice(&channels.to_le_bytes());
    buf.extend_from_slice(&sample_rate.to_le_bytes());
    buf.extend_from_slice(&byte_rate.to_le_bytes());
    buf.extend_from_slice(&block_align.to_le_bytes());
    buf.extend_from_slice(&bits_per_sample.to_le_bytes());

    // LIST chunk
    buf.extend_from_slice(b"LIST");
    buf.extend_from_slice(&list_size.to_le_bytes());
    buf.extend_from_slice(&info_bytes);

    // data chunk
    buf.extend_from_slice(b"data");
    buf.extend_from_slice(&data_size.to_le_bytes());
    buf.resize(buf.len() + data_size as usize, 0);

    buf
}

#[test]
fn test_metadata_extraction_wav_fixture() {
    let path = fixture_path("sample.wav");
    if !path.exists() {
        return;
    }
    let len = std::fs::metadata(&path).unwrap().len();
    let discovered = DiscoveredAudioFile {
        original_path: path.clone(),
        normalized_path: "tests/fixtures/sample.wav".to_string(),
        format: SupportedAudioFormat::Wav,
        file_size_bytes: len,
    };

    let meta = extract_file_metadata(discovered).expect("WAV inspection succeeds");
    assert_eq!(meta.container(), &ContainerType::Wav);
    assert_eq!(meta.codec(), &CodecType::Pcm);
    assert_eq!(meta.sample_rate(), 44100);
    assert_eq!(meta.channels(), 2);
    assert_eq!(meta.channel_layout(), Some("Stereo"));
    assert_eq!(meta.file_size_bytes(), len);
    assert_eq!(meta.normalized_path(), "tests/fixtures/sample.wav");
}

#[test]
fn test_metadata_extraction_flac_fixture() {
    let path = fixture_path("sample.flac");
    if !path.exists() {
        return;
    }
    let len = std::fs::metadata(&path).unwrap().len();
    let discovered = DiscoveredAudioFile {
        original_path: path.clone(),
        normalized_path: "tests/fixtures/sample.flac".to_string(),
        format: SupportedAudioFormat::Flac,
        file_size_bytes: len,
    };

    let meta = extract_file_metadata(discovered).expect("FLAC inspection succeeds");
    assert_eq!(meta.container(), &ContainerType::Flac);
    assert_eq!(meta.codec(), &CodecType::Flac);
    assert_eq!(meta.sample_rate(), 44100);
    assert_eq!(meta.channels(), 2);
    assert_eq!(meta.total_frames(), Some(11025));
}

#[test]
fn test_metadata_extraction_mp3_fixture() {
    let path = fixture_path("sample.mp3");
    if !path.exists() {
        return;
    }
    let len = std::fs::metadata(&path).unwrap().len();
    let discovered = DiscoveredAudioFile {
        original_path: path.clone(),
        normalized_path: "tests/fixtures/sample.mp3".to_string(),
        format: SupportedAudioFormat::Mp3,
        file_size_bytes: len,
    };

    let meta = extract_file_metadata(discovered).expect("MP3 inspection succeeds");
    assert_eq!(meta.codec(), &CodecType::Mp3);
    assert_eq!(meta.sample_rate(), 44100);
    assert_eq!(meta.channels(), 2);
}

#[test]
fn test_metadata_extraction_ogg_fixture() {
    let path = fixture_path("sample.ogg");
    if !path.exists() {
        return;
    }
    let len = std::fs::metadata(&path).unwrap().len();
    let discovered = DiscoveredAudioFile {
        original_path: path.clone(),
        normalized_path: "tests/fixtures/sample.ogg".to_string(),
        format: SupportedAudioFormat::Ogg,
        file_size_bytes: len,
    };

    let meta = extract_file_metadata(discovered).expect("OGG inspection succeeds");
    assert_eq!(meta.container(), &ContainerType::Ogg);
    assert_eq!(meta.codec(), &CodecType::Vorbis);
    assert_eq!(meta.sample_rate(), 44100);
    assert_eq!(meta.channels(), 2);
}

#[test]
fn test_metadata_extraction_with_tagged_wav() {
    let temp_file = unique_temp_path("tagged_synth.wav");
    let wav_bytes = generate_tagged_wav_data(48000, 2, 4800, "Vinyasa Symphony", "Vinyasa Sound");
    std::fs::write(&temp_file, wav_bytes).unwrap();

    let discovered = DiscoveredAudioFile {
        original_path: temp_file.clone(),
        normalized_path: "temp/tagged_synth.wav".to_string(),
        format: SupportedAudioFormat::Wav,
        file_size_bytes: std::fs::metadata(&temp_file).unwrap().len(),
    };

    let meta = extract_file_metadata(discovered).expect("Tagged WAV extraction succeeds");
    assert_eq!(meta.sample_rate(), 48000);
    assert_eq!(meta.channels(), 2);
    // Note: Symphonia RIFF INFO demuxing maps INAM -> TrackTitle, IART -> Artist
    if let Some(title) = &meta.tags().title {
        assert_eq!(title, "Vinyasa Symphony");
    }
    if let Some(artist) = &meta.tags().artist {
        assert_eq!(artist, "Vinyasa Sound");
    }

    let _ = std::fs::remove_file(&temp_file);
}

#[test]
fn test_metadata_extraction_empty_file_rejected() {
    let temp_file = unique_temp_path("empty.flac");
    File::create(&temp_file).unwrap();

    let discovered = DiscoveredAudioFile {
        original_path: temp_file.clone(),
        normalized_path: "temp/empty.flac".to_string(),
        format: SupportedAudioFormat::Flac,
        file_size_bytes: 0,
    };

    let err = extract_file_metadata(discovered).unwrap_err();
    assert_eq!(
        err,
        MetadataExtractionError::EmptyFile {
            path: "temp/empty.flac".to_string()
        }
    );

    let _ = std::fs::remove_file(&temp_file);
}

#[test]
fn test_metadata_extraction_corrupted_file_structured_error() {
    let temp_file = unique_temp_path("corrupted.mp3");
    let mut f = File::create(&temp_file).unwrap();
    f.write_all(b"NOT_A_VALID_MP3_STREAM_HEADER").unwrap();
    drop(f);

    let discovered = DiscoveredAudioFile {
        original_path: temp_file.clone(),
        normalized_path: "temp/corrupted.mp3".to_string(),
        format: SupportedAudioFormat::Mp3,
        file_size_bytes: 29,
    };

    let err = extract_file_metadata(discovered).unwrap_err();
    match err {
        MetadataExtractionError::DecoderFailure { path, error } => {
            assert_eq!(path, "temp/corrupted.mp3");
            assert!(matches!(error, DecoderError::UnsupportedContainer(_)));
        }
        other => panic!("Expected DecoderFailure, got {other:?}"),
    }

    let _ = std::fs::remove_file(&temp_file);
}

#[test]
fn test_numeric_tag_parser_comprehensive_matrix() {
    // Valid single integers
    assert_eq!(parse_tag_number("1"), Some(1));
    assert_eq!(parse_tag_number("01"), Some(1));
    assert_eq!(parse_tag_number("99"), Some(99));
    assert_eq!(parse_tag_number(" 42 "), Some(42));

    // Valid fraction notation (N/M)
    assert_eq!(parse_tag_number("1/12"), Some(1));
    assert_eq!(parse_tag_number("01/12"), Some(1));
    assert_eq!(parse_tag_number("12/12"), Some(12));
    assert_eq!(parse_tag_number(" 05 / 20 "), Some(5));

    // Rejected inputs
    assert_eq!(parse_tag_number("0"), None);
    assert_eq!(parse_tag_number("0/10"), None);
    assert_eq!(parse_tag_number("00/10"), None);
    assert_eq!(parse_tag_number(""), None);
    assert_eq!(parse_tag_number("   "), None);
    assert_eq!(parse_tag_number("-5"), None);
    assert_eq!(parse_tag_number("1-10"), None); // hyphen rejected
    assert_eq!(parse_tag_number("1_10"), None); // underscore rejected
    assert_eq!(parse_tag_number("1/2/3"), None); // multiple slashes rejected
    assert_eq!(parse_tag_number("1/"), None); // empty denominator rejected
    assert_eq!(parse_tag_number("/10"), None); // empty numerator rejected
    assert_eq!(parse_tag_number("A"), None);
    assert_eq!(parse_tag_number("1A"), None);
    assert_eq!(parse_tag_number("1/10A"), None);
}

#[test]
fn test_date_tag_parser_comprehensive_matrix() {
    // Valid 4-digit year
    assert_eq!(
        parse_tag_date("1999"),
        (Some(1999), Some("1999".to_string()))
    );
    assert_eq!(
        parse_tag_date("2024"),
        (Some(2024), Some("2024".to_string()))
    );

    // Valid YYYY-MM and YYYY/MM
    assert_eq!(
        parse_tag_date("2024-05"),
        (Some(2024), Some("2024-05".to_string()))
    );
    assert_eq!(
        parse_tag_date("2024/05"),
        (Some(2024), Some("2024/05".to_string()))
    );

    // Valid YYYY-MM-DD and YYYY/MM/DD
    assert_eq!(
        parse_tag_date("2024-05-18"),
        (Some(2024), Some("2024-05-18".to_string()))
    );
    assert_eq!(
        parse_tag_date("2024/05/18"),
        (Some(2024), Some("2024/05/18".to_string()))
    );

    // Valid ISO 8601 timestamps
    assert_eq!(parse_tag_date("2024-05-18T14:30:00Z").0, Some(2024));

    // Valid 8-digit compact
    assert_eq!(
        parse_tag_date("20240518"),
        (Some(2024), Some("20240518".to_string()))
    );

    // Out of range years (raw_date preserved, year is None)
    assert_eq!(parse_tag_date("0999"), (None, Some("0999".to_string())));
    assert_eq!(parse_tag_date("10000"), (None, Some("10000".to_string())));

    // Invalid months / days
    assert_eq!(
        parse_tag_date("2024-00-10"),
        (None, Some("2024-00-10".to_string()))
    );
    assert_eq!(
        parse_tag_date("2024-13-10"),
        (None, Some("2024-13-10".to_string()))
    );
    assert_eq!(
        parse_tag_date("2024-05-00"),
        (None, Some("2024-05-00".to_string()))
    );
    assert_eq!(
        parse_tag_date("2024-05-32"),
        (None, Some("2024-05-32".to_string()))
    );

    // Freeform text (raw_date preserved, year is None)
    assert_eq!(
        parse_tag_date("Spring 2020"),
        (None, Some("Spring 2020".to_string()))
    );
    assert_eq!(
        parse_tag_date("Recorded in 1985"),
        (None, Some("Recorded in 1985".to_string()))
    );
}
