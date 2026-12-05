//! # SONAR — LibraryIndex Test Suite (S6.3 Phase 5)
//!
//! Comprehensive verification of the in-memory `LibraryIndex` subsystem:
//! - Primary & secondary invariant enforcement
//! - Path-level discovery origins & deterministic source fallback
//! - Metadata provenance (Authoritative, Fallback, Partial, Unavailable)
//! - Cascading entity lifecycles (Album and Artist pruning)
//! - Staged transactional reconciliation & rollback safety
//! - Substring search & deterministic tie-breaking

use sonar::decoder::{AudioFileMetadata, AudioTags, CodecType, ContainerType, TrackInfo};
use sonar::domain::album::Album;
use sonar::domain::artist::Artist;
use sonar::domain::identifiers::{ArtistId, TrackId};
use sonar::domain::track::{Track, TrackSource};
use sonar::library::discovery::{
    DiscoveredAudioFile, DiscoveryCompletionStatus, DiscoveryIssue, DiscoveryIssueKind,
    DiscoveryResult, DiscoveryStats, SupportedAudioFormat,
};
use sonar::library::index::{DiscoveryOrigin, LibraryIndex, ProvenancedField, UpsertTrackResult};
use sonar::library::metadata::ExtractedFileMetadata;
use std::path::{Path, PathBuf};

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

#[allow(clippy::too_many_arguments)]
fn make_extracted_file(
    original_path: &str,
    normalized_path: &str,
    title: &str,
    artist: Option<&str>,
    album_artist: Option<&str>,
    album: Option<&str>,
    year: Option<u32>,
    duration_secs: Option<f64>,
    track_number: Option<u32>,
    disc_number: Option<u32>,
) -> ExtractedFileMetadata {
    let discovered = DiscoveredAudioFile {
        original_path: PathBuf::from(original_path),
        normalized_path: normalized_path.to_string(),
        format: SupportedAudioFormat::Flac,
        file_size_bytes: 5000,
    };
    let audio = AudioFileMetadata {
        file_path: original_path.to_string(),
        container: ContainerType::Flac,
        track: make_dummy_track_info(),
        tags: AudioTags {
            title: Some(title.to_string()),
            artist: artist.map(ToString::to_string),
            album_artist: album_artist.map(ToString::to_string),
            album: album.map(ToString::to_string),
            year,
            track_number,
            disc_number,
            ..Default::default()
        },
        duration_seconds: duration_secs,
        total_frames: duration_secs.map(|s| (s * 44100.0) as u64),
    };
    ExtractedFileMetadata::new(discovered, audio)
}

#[test]
fn test_insert_and_retrieve_tracks() {
    let mut index = LibraryIndex::new();
    let track_id = TrackId::new("trk-01").unwrap();
    let source = TrackSource::local("C:/Music/track1.flac").unwrap();
    let track = Track::new(track_id.clone(), "Song One", source).unwrap();
    let origin = DiscoveryOrigin::new(
        Path::new("C:/Music"),
        Path::new("C:/Music/track1.flac"),
        PathBuf::from("C:/Music/track1.flac"),
    );

    let res = index
        .upsert_track(track.clone(), origin, None, Vec::new(), Vec::new())
        .expect("upsert succeeds");
    assert_eq!(res, UpsertTrackResult::Inserted);
    assert_eq!(index.track_count(), 1);
    assert_eq!(index.track(&track_id), Some(&track));
    assert!(index.verify_invariants().is_ok());
}

#[test]
fn test_duplicate_metadata_with_distinct_identities() {
    let mut index = LibraryIndex::new();
    let root = Path::new("C:/Music");

    let t1_id = TrackId::new("C:/Music/AlbumA/song.flac").unwrap();
    let t1 = Track::new(
        t1_id.clone(),
        "Identical Song",
        TrackSource::local("C:/Music/AlbumA/song.flac").unwrap(),
    )
    .unwrap();
    let o1 = DiscoveryOrigin::new(
        root,
        Path::new("C:/Music/AlbumA/song.flac"),
        PathBuf::from("C:/Music/AlbumA/song.flac"),
    );

    let t2_id = TrackId::new("C:/Music/AlbumB/song.flac").unwrap();
    let t2 = Track::new(
        t2_id.clone(),
        "Identical Song",
        TrackSource::local("C:/Music/AlbumB/song.flac").unwrap(),
    )
    .unwrap();
    let o2 = DiscoveryOrigin::new(
        root,
        Path::new("C:/Music/AlbumB/song.flac"),
        PathBuf::from("C:/Music/AlbumB/song.flac"),
    );

    index
        .upsert_track(t1, o1, None, Vec::new(), Vec::new())
        .unwrap();
    index
        .upsert_track(t2, o2, None, Vec::new(), Vec::new())
        .unwrap();

    assert_eq!(index.track_count(), 2);
    assert_ne!(index.track(&t1_id), index.track(&t2_id));
    assert!(index.verify_invariants().is_ok());
}

#[test]
fn test_artist_and_album_relationship_consistency() {
    let mut index = LibraryIndex::new();
    let extracted = make_extracted_file(
        "C:/Music/DaftPunk/01.flac",
        "C:/Music/DaftPunk/01.flac",
        "One More Time",
        Some("Daft Punk"),
        Some("Daft Punk"),
        Some("Discovery"),
        Some(2001),
        Some(320.0),
        Some(1),
        Some(1),
    );

    let track = Track::from_extracted(&extracted).unwrap();
    let album = Album::from_extracted(&extracted).unwrap();
    let track_artist = Artist::from_extracted_track_artist(&extracted).unwrap();
    let album_artist = Artist::from_extracted_album_artist(&extracted).unwrap();

    let origin = DiscoveryOrigin::new(
        Path::new("C:/Music"),
        Path::new("C:/Music/DaftPunk/01.flac"),
        PathBuf::from("C:/Music/DaftPunk/01.flac"),
    );

    index
        .upsert_track(
            track.clone(),
            origin,
            album.clone(),
            track_artist.into_iter().collect(),
            album_artist.into_iter().collect(),
        )
        .unwrap();

    let art_id = ArtistId::new("Daft Punk").unwrap();
    let alb_id = album.unwrap().id;

    assert_eq!(index.track_count(), 1);
    assert_eq!(index.artist_count(), 1);
    assert_eq!(index.album_count(), 1);

    assert_eq!(index.tracks_by_artist(&art_id).len(), 1);
    assert_eq!(index.tracks_by_album(&alb_id).len(), 1);
    assert_eq!(index.albums_by_artist(&art_id).len(), 1);

    assert!(index.verify_invariants().is_ok());
}

#[test]
fn test_album_removal_after_final_track_disappears() {
    let mut index = LibraryIndex::new();
    let extracted = make_extracted_file(
        "C:/Music/Single/01.flac",
        "C:/Music/Single/01.flac",
        "Solo Tune",
        Some("Solo Artist"),
        None,
        Some("Solo Ep"),
        None,
        None,
        None,
        None,
    );

    let track = Track::from_extracted(&extracted).unwrap();
    let track_id = track.id.clone();
    let album = Album::from_extracted(&extracted).unwrap();
    let alb_id = album.as_ref().unwrap().id.clone();
    let track_artist = Artist::from_extracted_track_artist(&extracted).unwrap();

    let origin = DiscoveryOrigin::new(
        Path::new("C:/Music"),
        Path::new("C:/Music/Single/01.flac"),
        PathBuf::from("C:/Music/Single/01.flac"),
    );

    index
        .upsert_track(
            track,
            origin,
            album,
            track_artist.into_iter().collect(),
            Vec::new(),
        )
        .unwrap();

    assert_eq!(index.album_count(), 1);
    assert_eq!(index.artist_count(), 1);

    // Remove the only track in this album
    index.remove_track(&track_id).unwrap();

    assert_eq!(index.track_count(), 0);
    assert_eq!(index.album_count(), 0);
    assert_eq!(index.artist_count(), 0);
    assert_eq!(index.album(&alb_id), None);

    assert!(index.verify_invariants().is_ok());
}

#[test]
fn test_artist_cascading_cleanup() {
    let mut index = LibraryIndex::new();
    let ext1 = make_extracted_file(
        "C:/Music/Rock/01.flac",
        "C:/Music/Rock/01.flac",
        "Rock Track 1",
        Some("Shared Band"),
        None,
        Some("Rock Album"),
        None,
        None,
        None,
        None,
    );
    let ext2 = make_extracted_file(
        "C:/Music/Rock/02.flac",
        "C:/Music/Rock/02.flac",
        "Rock Track 2",
        Some("Shared Band"),
        None,
        Some("Rock Album"),
        None,
        None,
        None,
        None,
    );

    let t1 = Track::from_extracted(&ext1).unwrap();
    let t1_id = t1.id.clone();
    let t2 = Track::from_extracted(&ext2).unwrap();
    let t2_id = t2.id.clone();

    let alb = Album::from_extracted(&ext1).unwrap();
    let art = Artist::from_extracted_track_artist(&ext1).unwrap();
    let art_id = art.as_ref().unwrap().id.clone();

    let o1 = DiscoveryOrigin::new(
        Path::new("C:/Music"),
        Path::new("C:/Music/Rock/01.flac"),
        PathBuf::from("C:/Music/Rock/01.flac"),
    );
    let o2 = DiscoveryOrigin::new(
        Path::new("C:/Music"),
        Path::new("C:/Music/Rock/02.flac"),
        PathBuf::from("C:/Music/Rock/02.flac"),
    );

    index
        .upsert_track(
            t1,
            o1,
            alb.clone(),
            art.clone().into_iter().collect(),
            Vec::new(),
        )
        .unwrap();
    index
        .upsert_track(t2, o2, alb, art.into_iter().collect(), Vec::new())
        .unwrap();

    assert_eq!(index.track_count(), 2);
    assert_eq!(index.artist_count(), 1);

    // Remove first track; artist and album should survive
    index.remove_track(&t1_id).unwrap();
    assert_eq!(index.track_count(), 1);
    assert_eq!(index.artist_count(), 1);
    assert_eq!(index.album_count(), 1);
    assert!(index.verify_invariants().is_ok());

    // Remove second track; album and artist should cascade prune
    index.remove_track(&t2_id).unwrap();
    assert_eq!(index.track_count(), 0);
    assert_eq!(index.artist_count(), 0);
    assert_eq!(index.album_count(), 0);
    assert_eq!(index.artist(&art_id), None);
    assert!(index.verify_invariants().is_ok());
}

#[test]
fn test_album_artist_replacement_and_provenance() {
    let mut index = LibraryIndex::new();
    let ext = make_extracted_file(
        "C:/Music/Pop/01.flac",
        "C:/Music/Pop/01.flac",
        "Pop Song",
        Some("Artist A"),
        Some("Artist A"),
        Some("Pop Album"),
        None,
        None,
        None,
        None,
    );

    let track = Track::from_extracted(&ext).unwrap();
    let album = Album::from_extracted(&ext).unwrap().unwrap();
    let alb_id = album.id.clone();
    let art_a = Artist::from_extracted_album_artist(&ext).unwrap().unwrap();

    let origin = DiscoveryOrigin::new(
        Path::new("C:/Music"),
        Path::new("C:/Music/Pop/01.flac"),
        PathBuf::from("C:/Music/Pop/01.flac"),
    );

    index
        .upsert_track(track, origin, Some(album), vec![art_a.clone()], vec![art_a])
        .unwrap();

    assert_eq!(index.artist_count(), 1);

    // Authoritative replacement of album artists with Artist B
    let art_b = Artist::new(ArtistId::new("Artist B").unwrap(), "Artist B").unwrap();
    let art_b_id = art_b.id.clone();

    let replaced = index
        .update_album_artists(
            &alb_id,
            ProvenancedField::authoritative(vec![art_b.clone()]),
        )
        .expect("update succeeds");
    assert!(replaced);

    let updated_album = index.album(&alb_id).unwrap();
    assert_eq!(updated_album.artists, vec![art_b_id.clone()]);
    assert_eq!(index.albums_by_artist(&art_b_id).len(), 1);
    // Artist A still referenced by track performing artist!
    assert_eq!(index.artist_count(), 2);

    // Fallback update must NOT overwrite Authoritative
    let blocked = index
        .update_album_artists(
            &alb_id,
            ProvenancedField::fallback(vec![Artist::new(
                ArtistId::new("Fallback Art").unwrap(),
                "Fallback Art",
            )
            .unwrap()]),
        )
        .unwrap();
    assert!(!blocked);
    assert_eq!(index.album(&alb_id).unwrap().artists, vec![art_b_id]);

    // Unavailable must NOT overwrite
    let unav_blocked = index
        .update_album_artists(&alb_id, ProvenancedField::Unavailable)
        .unwrap();
    assert!(!unav_blocked);

    assert!(index.verify_invariants().is_ok());
}

#[test]
fn test_track_artist_replacement() {
    let mut index = LibraryIndex::new();
    let ext = make_extracted_file(
        "C:/Music/Solo/01.flac",
        "C:/Music/Solo/01.flac",
        "Solo Song",
        Some("Initial Artist"),
        None,
        None,
        None,
        None,
        None,
        None,
    );

    let track = Track::from_extracted(&ext).unwrap();
    let track_id = track.id.clone();
    let initial_art = Artist::from_extracted_track_artist(&ext).unwrap().unwrap();
    let initial_art_id = initial_art.id.clone();

    let origin = DiscoveryOrigin::new(
        Path::new("C:/Music"),
        Path::new("C:/Music/Solo/01.flac"),
        PathBuf::from("C:/Music/Solo/01.flac"),
    );

    index
        .upsert_track(track, origin, None, vec![initial_art], Vec::new())
        .unwrap();

    assert_eq!(index.artist_count(), 1);

    // Authoritative update of track artist to New Performer
    let new_art = Artist::new(ArtistId::new("New Performer").unwrap(), "New Performer").unwrap();
    let new_art_id = new_art.id.clone();

    let res = index
        .update_track_artists(&track_id, ProvenancedField::authoritative(vec![new_art]))
        .unwrap();
    assert!(res);

    assert_eq!(index.track(&track_id).unwrap().artists, vec![new_art_id]);
    // Initial artist was unreferenced and must be pruned
    assert_eq!(index.artist(&initial_art_id), None);
    assert_eq!(index.artist_count(), 1);

    assert!(index.verify_invariants().is_ok());
}

#[test]
fn test_authoritative_scalar_replacement_and_clearing() {
    let mut index = LibraryIndex::new();
    let ext = make_extracted_file(
        "C:/Music/Jazz/01.flac",
        "C:/Music/Jazz/01.flac",
        "Jazz Song",
        Some("Jazz Artist"),
        Some("Jazz Artist"),
        Some("Blue Note"),
        Some(1960),
        None,
        None,
        None,
    );

    let track = Track::from_extracted(&ext).unwrap();
    let album = Album::from_extracted(&ext).unwrap().unwrap();
    let alb_id = album.id.clone();
    let art = Artist::from_extracted_album_artist(&ext).unwrap().unwrap();

    let origin = DiscoveryOrigin::new(
        Path::new("C:/Music"),
        Path::new("C:/Music/Jazz/01.flac"),
        PathBuf::from("C:/Music/Jazz/01.flac"),
    );

    index
        .upsert_track(track, origin, Some(album), vec![art.clone()], vec![art])
        .unwrap();

    assert_eq!(index.album(&alb_id).unwrap().release_year, Some(1960));

    // Authoritative clear
    index
        .update_album_release_year(&alb_id, ProvenancedField::authoritative(None))
        .unwrap();
    assert_eq!(index.album(&alb_id).unwrap().release_year, None);

    // Authoritative replace with artwork
    index
        .update_album_artwork_uri(
            &alb_id,
            ProvenancedField::authoritative(Some("file:///art.jpg".to_string())),
        )
        .unwrap();
    assert_eq!(
        index.album(&alb_id).unwrap().artwork_uri.as_deref(),
        Some("file:///art.jpg")
    );

    assert!(index.verify_invariants().is_ok());
}

#[test]
fn test_multiple_origins_and_symlink_removal_with_source_fallback() {
    let mut index = LibraryIndex::new();
    let root = Path::new("C:/Music");
    let track_id = TrackId::new("C:/Music/real_song.flac").unwrap();

    // Primary source origin
    let source_path = PathBuf::from("C:/Music/real_song.flac");
    let track = Track::new(
        track_id.clone(),
        "Symlink Song",
        TrackSource::local("C:/Music/symlink1.flac").unwrap(),
    )
    .unwrap();

    let o1 = DiscoveryOrigin::new(
        root,
        Path::new("C:/Music/symlink1.flac"),
        source_path.clone(),
    );
    let o2 = DiscoveryOrigin::new(root, Path::new("C:/Music/symlink2.flac"), source_path);

    index
        .upsert_track(track, o1, None, Vec::new(), Vec::new())
        .unwrap();
    let add_res = index
        .upsert_track(
            index.track(&track_id).unwrap().clone(),
            o2,
            None,
            Vec::new(),
            Vec::new(),
        )
        .unwrap();
    assert_eq!(add_res, UpsertTrackResult::OriginAdded);

    let origins = index.origins_for_track(&track_id).unwrap();
    assert_eq!(origins.len(), 2);

    // Remove symlink1 (which matches current track.source uri)
    let removed = index
        .remove_origin(&track_id, "C:/Music/symlink1.flac")
        .unwrap();
    assert!(removed);

    // Track must survive and its origin count must now be 1
    assert_eq!(index.track_count(), 1);
    let rem_origins = index.origins_for_track(&track_id).unwrap();
    assert_eq!(rem_origins.len(), 1);

    // Track source should have fallen back to surviving origin
    let surviving_track = index.track(&track_id).unwrap();
    assert_eq!(surviving_track.source.uri(), "C:/Music/real_song.flac");

    assert!(index.verify_invariants().is_ok());
}

#[test]
fn test_inaccessible_subtree_and_partial_scan_protection() {
    let mut index = LibraryIndex::new();
    let ext1 = make_extracted_file(
        "C:/Music/Accessible/01.flac",
        "C:/Music/Accessible/01.flac",
        "Track In Accessible",
        Some("Artist"),
        None,
        None,
        None,
        None,
        None,
        None,
    );
    let ext2 = make_extracted_file(
        "C:/Music/ProtectedFolder/02.flac",
        "C:/Music/ProtectedFolder/02.flac",
        "Track In Protected",
        Some("Artist"),
        None,
        None,
        None,
        None,
        None,
        None,
    );

    let t1 = Track::from_extracted(&ext1).unwrap();
    let t2 = Track::from_extracted(&ext2).unwrap();
    let t2_id = t2.id.clone();
    let art = Artist::from_extracted_track_artist(&ext1).unwrap();

    let root = Path::new("C:/Music");
    let o1 = DiscoveryOrigin::new(
        root,
        Path::new("C:/Music/Accessible/01.flac"),
        PathBuf::from("C:/Music/Accessible/01.flac"),
    );
    let o2 = DiscoveryOrigin::new(
        root,
        Path::new("C:/Music/ProtectedFolder/02.flac"),
        PathBuf::from("C:/Music/ProtectedFolder/02.flac"),
    );

    index
        .upsert_track(t1, o1, None, art.clone().into_iter().collect(), Vec::new())
        .unwrap();
    index
        .upsert_track(t2, o2, None, art.into_iter().collect(), Vec::new())
        .unwrap();

    assert_eq!(index.track_count(), 2);

    // Perform reconciliation where ProtectedFolder was inaccessible
    let discovery = DiscoveryResult {
        root_path: PathBuf::from("C:/Music"),
        normalized_root: "C:/Music".to_string(),
        discovered_files: vec![ext1.discovered.clone()],
        issues: vec![DiscoveryIssue {
            path: "C:/Music/ProtectedFolder".to_string(),
            kind: DiscoveryIssueKind::InaccessibleDirectory,
            detail: "Permission denied".to_string(),
        }],
        inaccessible_directories: vec!["C:/Music/ProtectedFolder".to_string()],
        stats: DiscoveryStats::default(),
        status: DiscoveryCompletionStatus::CompletedWithIssues,
    };

    let report = index.reconcile(&discovery, vec![ext1], &[]).unwrap();

    assert_eq!(report.protected_origins_retained, 1);
    assert_eq!(report.tracks_removed, 0);
    assert_eq!(index.track_count(), 2);
    assert!(index.track(&t2_id).is_some());
    assert!(index.verify_invariants().is_ok());
}

#[test]
fn test_reconciliation_extraction_failure_safety() {
    let mut index = LibraryIndex::new();
    let ext = make_extracted_file(
        "C:/Music/Failing/bad.flac",
        "C:/Music/Failing/bad.flac",
        "Existing Song",
        Some("Artist"),
        None,
        None,
        None,
        None,
        None,
        None,
    );

    let track = Track::from_extracted(&ext).unwrap();
    let track_id = track.id.clone();
    let art = Artist::from_extracted_track_artist(&ext).unwrap();

    let root = Path::new("C:/Music");
    let origin = DiscoveryOrigin::new(
        root,
        Path::new("C:/Music/Failing/bad.flac"),
        PathBuf::from("C:/Music/Failing/bad.flac"),
    );

    index
        .upsert_track(track, origin, None, art.into_iter().collect(), Vec::new())
        .unwrap();
    assert_eq!(index.track_count(), 1);

    // Rescan discovers file, but metadata extraction fails
    let discovery = DiscoveryResult {
        root_path: PathBuf::from("C:/Music"),
        normalized_root: "C:/Music".to_string(),
        discovered_files: vec![ext.discovered],
        issues: Vec::new(),
        inaccessible_directories: Vec::new(),
        stats: DiscoveryStats::default(),
        status: DiscoveryCompletionStatus::CompletedCleanly,
    };

    let report = index
        .reconcile(
            &discovery,
            Vec::new(),
            &["C:/Music/Failing/bad.flac".to_string()],
        )
        .unwrap();

    assert_eq!(report.protected_origins_retained, 1);
    assert_eq!(report.tracks_removed, 0);
    assert_eq!(index.track_count(), 1);
    assert!(index.track(&track_id).is_some());
    assert!(index.verify_invariants().is_ok());
}

#[test]
fn test_search_and_deterministic_tie_breaking() {
    let mut index = LibraryIndex::new();
    let root = Path::new("C:/Music");

    let t1_id = TrackId::new("C:/Music/aaa.flac").unwrap();
    let t1 = Track::new(
        t1_id.clone(),
        "SONG",
        TrackSource::local("C:/Music/aaa.flac").unwrap(),
    )
    .unwrap();
    let o1 = DiscoveryOrigin::new(
        root,
        Path::new("C:/Music/aaa.flac"),
        PathBuf::from("C:/Music/aaa.flac"),
    );

    let t2_id = TrackId::new("C:/Music/bbb.flac").unwrap();
    let t2 = Track::new(
        t2_id.clone(),
        "song",
        TrackSource::local("C:/Music/bbb.flac").unwrap(),
    )
    .unwrap();
    let o2 = DiscoveryOrigin::new(
        root,
        Path::new("C:/Music/bbb.flac"),
        PathBuf::from("C:/Music/bbb.flac"),
    );

    index
        .upsert_track(t1, o1, None, Vec::new(), Vec::new())
        .unwrap();
    index
        .upsert_track(t2, o2, None, Vec::new(), Vec::new())
        .unwrap();

    let search_results = index.search("song");
    assert_eq!(search_results.len(), 2);
    // Lowercase titles are identical ("song"), tie broken deterministically by TrackId
    assert_eq!(search_results[0].id, t1_id);
    assert_eq!(search_results[1].id, t2_id);

    // Empty search query yields empty list
    assert!(index.search("   ").is_empty());

    assert!(index.verify_invariants().is_ok());
}
