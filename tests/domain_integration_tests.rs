//! # SONAR — Domain Integration Test Suite (S6.3 Phase 4)
//!
//! Verifies mapping from extracted library metadata to strongly-typed domain
//! entities (`Track`, `Artist`, `Album`), enforcing architectural safeguards:
//! - Separation of normalized location-based identity from original OS playback paths.
//! - Collision-resistant album identity across artists.
//! - Strict distinction between track artist and album artist.
//! - Exclusion of synthetic "Unknown" entities from domain data.
//! - Safe, non-panicking duration conversions across extreme and invalid values.
//! - Direct mapping of track numbers and disc numbers.
//! - Filename-based fallback when title tags are missing or blank.

use sonar::decoder::{AudioFileMetadata, AudioTags, CodecType, ContainerType, TrackInfo};
use sonar::domain::album::Album;
use sonar::domain::artist::Artist;
use sonar::domain::identifiers::{ArtistId, TrackId};
use sonar::domain::track::{safe_duration_from_secs_f64, Track, TrackSource};
use sonar::library::discovery::{DiscoveredAudioFile, SupportedAudioFormat};
use sonar::library::metadata::{extract_file_metadata, ExtractedFileMetadata};
use std::path::{Path, PathBuf};
use std::time::Duration;

fn make_dummy_track_info() -> TrackInfo {
    TrackInfo {
        track_index: 0,
        codec: CodecType::Flac,
        sample_rate: 44100,
        channels: 2,
        bit_depth: Some(16),
        channel_layout: Some("Stereo".to_string()),
    }
}

fn make_extracted(
    original_path: &str,
    normalized_path: &str,
    tags: AudioTags,
    duration_seconds: Option<f64>,
) -> ExtractedFileMetadata {
    let discovered = DiscoveredAudioFile {
        original_path: PathBuf::from(original_path),
        normalized_path: normalized_path.to_string(),
        format: SupportedAudioFormat::Flac,
        file_size_bytes: 4096,
    };
    let audio = AudioFileMetadata {
        file_path: original_path.to_string(),
        container: ContainerType::Flac,
        track: make_dummy_track_info(),
        tags,
        duration_seconds,
        total_frames: Some(44100 * 180),
    };
    ExtractedFileMetadata::new(discovered, audio)
}

#[test]
fn test_track_identity_and_source_separation_preserves_os_path() {
    let original = r"\\server\music\rock\song.flac";
    let normalized = "//server/music/rock/song.flac";

    let extracted = make_extracted(
        original,
        normalized,
        AudioTags {
            title: Some("Song Title".to_string()),
            artist: Some("Rock Band".to_string()),
            ..Default::default()
        },
        Some(185.0),
    );

    let track = Track::from_extracted(&extracted).expect("Track construction succeeds");

    // Location-based identity uses normalized path
    assert_eq!(track.id, TrackId::new(normalized).unwrap());
    // Playback access source preserves exact original OS path
    assert_eq!(
        track.source,
        TrackSource::LocalFile {
            path: original.to_string()
        }
    );
}

#[test]
fn test_duplicate_metadata_with_distinct_paths_yields_distinct_track_ids() {
    let tags = AudioTags {
        title: Some("Identical Title".to_string()),
        artist: Some("Same Artist".to_string()),
        album: Some("Same Album".to_string()),
        track_number: Some(1),
        disc_number: Some(1),
        year: Some(2020),
        ..Default::default()
    };

    let track1_extracted = make_extracted(
        "C:/Music/LibraryA/01.flac",
        "C:/Music/LibraryA/01.flac",
        tags.clone(),
        Some(200.0),
    );
    let track2_extracted = make_extracted(
        "D:/Backup/LibraryB/01.flac",
        "D:/Backup/LibraryB/01.flac",
        tags,
        Some(200.0),
    );

    let track1 = Track::from_extracted(&track1_extracted).unwrap();
    let track2 = Track::from_extracted(&track2_extracted).unwrap();

    assert_eq!(track1.title, track2.title);
    assert_eq!(track1.artists, track2.artists);
    assert_eq!(track1.album, track2.album);
    // Crucial: Track IDs must remain distinct because paths differ
    assert_ne!(track1.id, track2.id);
    assert_ne!(track1.source, track2.source);
}

#[test]
fn test_album_identical_titles_different_artists_collision_avoidance() {
    let queen_album_tags = AudioTags {
        title: Some("Bohemian Rhapsody".to_string()),
        artist: Some("Queen".to_string()),
        album: Some("Greatest Hits".to_string()),
        ..Default::default()
    };
    let foo_album_tags = AudioTags {
        title: Some("Everlong".to_string()),
        artist: Some("Foo Fighters".to_string()),
        album: Some("Greatest Hits".to_string()),
        ..Default::default()
    };

    let extracted_queen = make_extracted(
        "C:/Music/Queen/01.flac",
        "C:/Music/Queen/01.flac",
        queen_album_tags,
        Some(354.0),
    );
    let extracted_foo = make_extracted(
        "C:/Music/Foo/01.flac",
        "C:/Music/Foo/01.flac",
        foo_album_tags,
        Some(250.0),
    );

    let track_queen = Track::from_extracted(&extracted_queen).unwrap();
    let track_foo = Track::from_extracted(&extracted_foo).unwrap();

    let album_queen = Album::from_extracted(&extracted_queen).unwrap().unwrap();
    let album_foo = Album::from_extracted(&extracted_foo).unwrap().unwrap();

    // Verify albums have identical titles but distinct IDs
    assert_eq!(album_queen.title, "Greatest Hits");
    assert_eq!(album_foo.title, "Greatest Hits");
    assert_ne!(album_queen.id, album_foo.id);

    assert_eq!(album_queen.id.as_str(), "A:5:Queen13:Greatest Hits");
    assert_eq!(album_foo.id.as_str(), "A:12:Foo Fighters13:Greatest Hits");

    // Verify track album links match their respective distinct album IDs
    assert_eq!(track_queen.album, Some(album_queen.id));
    assert_eq!(track_foo.album, Some(album_foo.id));
}

#[test]
fn test_album_artist_does_not_overwrite_track_artist() {
    let tags = AudioTags {
        title: Some("Get Lucky".to_string()),
        artist: Some("Daft Punk ft. Pharrell Williams".to_string()), // track artist
        album_artist: Some("Daft Punk".to_string()),                 // album artist
        album: Some("Random Access Memories".to_string()),
        track_number: Some(8),
        disc_number: Some(1),
        year: Some(2013),
        ..Default::default()
    };

    let extracted = make_extracted(
        "C:/Music/DaftPunk/08.flac",
        "C:/Music/DaftPunk/08.flac",
        tags,
        Some(248.0),
    );

    let track = Track::from_extracted(&extracted).unwrap();
    let album = Album::from_extracted(&extracted).unwrap().unwrap();
    let track_artist = Artist::from_extracted_track_artist(&extracted)
        .unwrap()
        .unwrap();
    let album_artist = Artist::from_extracted_album_artist(&extracted)
        .unwrap()
        .unwrap();

    // Track artist must remain the performer, NOT overwritten by album_artist
    assert_eq!(track.artists.len(), 1);
    assert_eq!(
        track.artists[0],
        ArtistId::new("Daft Punk ft. Pharrell Williams").unwrap()
    );
    assert_eq!(track_artist.name, "Daft Punk ft. Pharrell Williams");

    // Album artist belongs to Album entity
    assert_eq!(album.artists.len(), 1);
    assert_eq!(album.artists[0], ArtistId::new("Daft Punk").unwrap());
    assert_eq!(album_artist.name, "Daft Punk");

    // Album identity is keyed by album artist
    assert_eq!(album.id.as_str(), "A:9:Daft Punk22:Random Access Memories");
    assert_eq!(track.album, Some(album.id));
}

#[test]
fn test_missing_and_blank_metadata_produces_no_synthetic_entities() {
    let tags = AudioTags {
        title: Some("Solo Acoustic".to_string()),
        artist: Some("   \t  ".to_string()), // blank artist
        album_artist: None,
        album: None, // no album
        ..Default::default()
    };

    let extracted = make_extracted(
        "C:/Music/untitled/tune.flac",
        "C:/Music/untitled/tune.flac",
        tags,
        Some(120.0),
    );

    let track = Track::from_extracted(&extracted).unwrap();
    let album = Album::from_extracted(&extracted).unwrap();
    let track_artist = Artist::from_extracted_track_artist(&extracted).unwrap();
    let album_artist = Artist::from_extracted_album_artist(&extracted).unwrap();

    // No synthetic "Unknown Artist" entity created
    assert!(track.artists.is_empty());
    assert_eq!(track.album, None);
    assert_eq!(album, None);
    assert_eq!(track_artist, None);
    assert_eq!(album_artist, None);
}

#[test]
fn test_filename_based_title_fallback_when_title_absent_or_whitespace() {
    let test_cases = [
        (None, "my_recording"),
        (Some("".to_string()), "my_recording"),
        (Some("   \r\n\t ".to_string()), "my_recording"),
        (Some("Real Title".to_string()), "Real Title"),
    ];

    for (raw_title, expected_title) in test_cases {
        let extracted = make_extracted(
            "C:/Music/Sessions/my_recording.flac",
            "C:/Music/Sessions/my_recording.flac",
            AudioTags {
                title: raw_title,
                ..Default::default()
            },
            None,
        );

        let track = Track::from_extracted(&extracted).unwrap();
        assert_eq!(track.title, expected_title);
    }
}

#[test]
fn test_track_and_disc_number_mapping_from_tags() {
    let tags = AudioTags {
        title: Some("Track 12".to_string()),
        track_number: Some(12),
        disc_number: Some(2),
        ..Default::default()
    };

    let extracted = make_extracted(
        "C:/Music/disc2_12.flac",
        "C:/Music/disc2_12.flac",
        tags,
        Some(300.0),
    );

    let track = Track::from_extracted(&extracted).unwrap();
    assert_eq!(track.track_number, Some(12));
    assert_eq!(track.disc_number, Some(2));
}

#[test]
fn test_duration_validation_matrix_extremes_and_invalids() {
    // Check safe_duration_from_secs_f64 helper directly
    assert_eq!(safe_duration_from_secs_f64(0.0), Some(Duration::ZERO));
    assert_eq!(
        safe_duration_from_secs_f64(0.5),
        Some(Duration::from_millis(500))
    );
    assert_eq!(
        safe_duration_from_secs_f64(3600.0),
        Some(Duration::from_secs(3600))
    );

    // Negative, infinite, NaN, and overflow values must yield None, never panic
    assert_eq!(safe_duration_from_secs_f64(-0.0001), None);
    assert_eq!(safe_duration_from_secs_f64(-1.0), None);
    assert_eq!(safe_duration_from_secs_f64(-1e20), None);
    assert_eq!(safe_duration_from_secs_f64(f64::NAN), None);
    assert_eq!(safe_duration_from_secs_f64(f64::INFINITY), None);
    assert_eq!(safe_duration_from_secs_f64(f64::NEG_INFINITY), None);
    assert_eq!(safe_duration_from_secs_f64(1e30), None);

    // Test conversion through Track::from_extracted with invalid duration
    let extracted_nan = make_extracted(
        "C:/Music/test.flac",
        "C:/Music/test.flac",
        AudioTags {
            title: Some("NaN Track".to_string()),
            ..Default::default()
        },
        Some(f64::NAN),
    );
    let track = Track::from_extracted(&extracted_nan).unwrap();
    assert_eq!(track.duration, None);

    let extracted_inf = make_extracted(
        "C:/Music/test.flac",
        "C:/Music/test.flac",
        AudioTags {
            title: Some("Inf Track".to_string()),
            ..Default::default()
        },
        Some(f64::INFINITY),
    );
    let track_inf = Track::from_extracted(&extracted_inf).unwrap();
    assert_eq!(track_inf.duration, None);
}

#[test]
fn test_domain_integration_from_real_audio_fixtures() {
    let fixtures = [
        ("tests/fixtures/sample.wav", SupportedAudioFormat::Wav),
        ("tests/fixtures/sample.flac", SupportedAudioFormat::Flac),
        ("tests/fixtures/sample.mp3", SupportedAudioFormat::Mp3),
        ("tests/fixtures/sample.ogg", SupportedAudioFormat::Ogg),
    ];

    for (rel_path, expected_format) in fixtures {
        let p = Path::new(rel_path);
        let discovered = DiscoveredAudioFile {
            original_path: p.to_path_buf(),
            normalized_path: rel_path.to_string(),
            format: expected_format,
            file_size_bytes: std::fs::metadata(p).unwrap().len(),
        };

        let extracted = extract_file_metadata(discovered)
            .unwrap_or_else(|e| panic!("Extraction failed for {rel_path}: {e}"));

        let track = Track::from_extracted(&extracted)
            .unwrap_or_else(|e| panic!("Track mapping failed for {rel_path}: {e}"));

        assert_eq!(track.id.as_str(), rel_path);
        assert_eq!(
            track.source,
            TrackSource::LocalFile {
                path: rel_path.to_string()
            }
        );
        assert_eq!(track.title, "sample"); // fixture files have no title tag, stem fallback works
        assert!(track.duration.is_some());
    }
}
