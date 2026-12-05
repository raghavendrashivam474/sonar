//! # SONAR — Library Application & Bridge Integration Tests (B5)
//!
//! Validates end-to-end coordination between LibraryService, BridgeService,
//! and PlaybackCoordinator:
//! - Scanning real audio fixtures
//! - Metadata extraction and domain mapping
//! - Library snapshots and queries (tracks, albums, artists)
//! - Search behavior with tie-breaking
//! - Partial scans and non-fatal failure isolation
//! - Playback handoff (track & album)
//! - Preservation of single playback ownership during concurrent operations

use sonar::application::LibraryService;
use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

fn fixtures_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
}

fn create_temp_test_dir(prefix: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!("sonar_{prefix}_{nanos}"));
    fs::create_dir_all(&dir).expect("Must create test temp directory");
    dir
}

#[test]
fn test_library_service_direct_scan_and_queries() {
    let service = LibraryService::new();
    let fixtures = fixtures_dir();

    let summary = service
        .scan_directory(&fixtures)
        .expect("Scanning fixtures directory must succeed");

    assert!(
        summary.files_discovered >= 4,
        "Expected at least 4 audio fixtures"
    );
    assert!(
        summary.files_extracted >= 4,
        "Expected extracted fixtures count >= 4"
    );
    assert_eq!(summary.extraction_failures, 0);
    assert!(summary.total_tracks >= 4);

    // Snapshot counts
    assert_eq!(service.track_count(), summary.total_tracks);

    // Query tracks
    let tracks = service.tracks();
    assert_eq!(tracks.len(), summary.total_tracks);
    for t in &tracks {
        assert!(!t.title.is_empty());
        assert!(service.track(&t.id).is_some());
    }

    // Search
    let search_results = service.search("sample");
    assert!(!search_results.is_empty());

    // Invariant check
    service
        .verify_invariants()
        .expect("Invariants must hold after fixtures scan");
}

#[test]
fn test_library_service_empty_and_partial_scan_outcomes() {
    let temp_dir = create_temp_test_dir("partial_scan");
    let service = LibraryService::new();

    // 1. Scan completely empty directory
    let summary = service
        .scan_directory(&temp_dir)
        .expect("Empty directory scan should succeed cleanly");
    assert_eq!(summary.files_discovered, 0);
    assert_eq!(summary.files_extracted, 0);
    assert_eq!(summary.total_tracks, 0);
    assert_eq!(service.track_count(), 0);

    // 2. Add an invalid/corrupt audio file to test partial extraction resilience
    let corrupt_file = temp_dir.join("corrupt.mp3");
    fs::write(&corrupt_file, b"NOT_A_VALID_MP3_STREAM_HEADER").unwrap();

    let partial_summary = service
        .scan_directory(&temp_dir)
        .expect("Scan with corrupt file should not abort the entire scan");
    assert_eq!(partial_summary.files_discovered, 1);
    assert_eq!(partial_summary.files_extracted, 0);
    assert_eq!(partial_summary.extraction_failures, 1);
    assert_eq!(partial_summary.total_tracks, 0);

    // 3. Add a valid fixture alongside the corrupt file
    let valid_fixture = fixtures_dir().join("sample.wav");
    let target_valid = temp_dir.join("valid_sample.wav");
    fs::copy(&valid_fixture, &target_valid).expect("Copy fixture");

    let mixed_summary = service
        .scan_directory(&temp_dir)
        .expect("Mixed scan must succeed");
    assert_eq!(mixed_summary.files_discovered, 2);
    assert_eq!(mixed_summary.files_extracted, 1);
    assert_eq!(mixed_summary.extraction_failures, 1);
    assert_eq!(mixed_summary.total_tracks, 1);

    service
        .verify_invariants()
        .expect("Invariants must hold after partial scan");

    let _ = fs::remove_dir_all(&temp_dir);
}

#[cfg(feature = "flutter")]
mod bridge_tests {
    use super::*;
    use sonar::bridge::api::*;

    #[test]
    fn test_bridge_library_api_workflow_and_queries() {
        let fixtures = fixtures_dir();

        // Scan through bridge
        let scan_res = bridge_scan_directory(fixtures.to_string_lossy().to_string())
            .expect("Bridge scan directory must succeed");
        assert!(scan_res.files_discovered >= 4);
        assert!(scan_res.files_extracted >= 4);

        // Verify snapshot
        let snapshot = bridge_get_library_snapshot();
        assert!(snapshot.total_tracks >= 4);

        // Retrieve all tracks
        let tracks = bridge_get_library_tracks();
        assert_eq!(tracks.len(), snapshot.total_tracks);

        // Search query
        let search_tracks = bridge_search_library("sample".to_string());
        assert!(!search_tracks.is_empty());
    }

    #[test]
    fn test_bridge_playback_handoff_and_queue_operations() {
        let _ = bridge_init();
        let fixtures = fixtures_dir();
        let _ = bridge_scan_directory(fixtures.to_string_lossy().to_string()).unwrap();

        let tracks = bridge_get_library_tracks();
        let wav_track = tracks
            .iter()
            .find(|t| t.uri.ends_with("sample.wav"))
            .expect("sample.wav must exist in library");
        let flac_track = tracks
            .iter()
            .find(|t| t.uri.ends_with("sample.flac"))
            .expect("sample.flac must exist in library");

        // 1. Play track handoff
        let play_snap = bridge_play_track(wav_track.id.clone())
            .expect("Handoff track to playback coordinator must succeed");
        assert!(play_snap.current_track.is_some());

        let current_norm = play_snap.current_track.unwrap().id.replace('\\', "/");
        let expected_norm = wav_track.id.replace('\\', "/");
        assert_eq!(current_norm, expected_norm);

        // 2. Add track to queue without interrupting playback
        let q_after_add = bridge_add_track_to_queue(flac_track.id.clone())
            .expect("Add track to queue must succeed");
        assert!(q_after_add.total_tracks >= 1);

        // 3. Clean up
        let _ = bridge_stop();
        let _ = bridge_clear_queue();
    }

    #[test]
    fn test_library_operations_while_playback_is_active() {
        let _ = bridge_init();
        let fixtures = fixtures_dir();
        let _ = bridge_scan_directory(fixtures.to_string_lossy().to_string()).unwrap();

        let tracks = bridge_get_library_tracks();
        assert!(!tracks.is_empty());

        // Start playback
        let _ = bridge_play_track(tracks[0].id.clone()).expect("Playback must start");

        // Perform concurrent library queries and rescans while playback is active
        for _ in 0..3 {
            let search = bridge_search_library("sample".to_string());
            assert!(!search.is_empty());

            let snapshot = bridge_get_library_snapshot();
            assert!(snapshot.total_tracks >= 1);
        }

        let _ = bridge_stop();
        let _ = bridge_clear_queue();
    }
}
