//! # SONAR — Domain & Queue End-to-End Integration Test
//!
//! Validates the demonstrable end-product criteria defined in S6.1 Section 11.1:
//! - Construct valid Track entities with Artist and Album associations.
//! - Construct a Playlist with ordered track references.
//! - Manage a Queue across insertion, removal, reordering, and navigation.
//! - Verify state handling when removing the current entry.
//! - Verify typed errors on invalid operations leave queue state intact.
//! - Executes 100% independently of CPAL audio hardware, decoders, or filesystem.

use sonar::domain::{
    Album, AlbumId, Artist, ArtistId, PlaybackContext, PlaybackDomainState,
    PlaybackTransitionEvent, Playlist, PlaylistId, Queue, QueueError, Track, TrackId, TrackSource,
};
use std::time::Duration;

#[test]
fn test_demonstrable_end_product_complete_workflow() {
    // ------------------------------------------------------------------------
    // Step 1: Construct Artists and Albums
    // ------------------------------------------------------------------------
    let artist_id = ArtistId::new("art-daft-punk").expect("valid artist id");
    let artist = Artist::new(artist_id.clone(), "Daft Punk")
        .expect("valid artist")
        .with_biography("French electronic music duo formed in 1993.");

    let album_id = AlbumId::new("alb-discovery").expect("valid album id");
    let album = Album::new(album_id.clone(), "Discovery")
        .expect("valid album")
        .with_artist(artist_id.clone())
        .with_release_year(2001);

    assert_eq!(artist.name, "Daft Punk");
    assert_eq!(album.title, "Discovery");
    assert_eq!(album.artists, vec![artist_id.clone()]);

    // ------------------------------------------------------------------------
    // Step 2: Construct Tracks with Associations
    // ------------------------------------------------------------------------
    let t1_id = TrackId::new("trk-one-more-time").expect("valid track id");
    let t1 = Track::new(
        t1_id.clone(),
        "One More Time",
        TrackSource::local("/music/one_more_time.flac").expect("valid source"),
    )
    .expect("valid track")
    .with_artist(artist_id.clone())
    .with_album(album_id.clone())
    .with_duration(Duration::from_secs(320))
    .with_track_number(1);

    let t2_id = TrackId::new("trk-aerodynamic").expect("valid track id");
    let t2 = Track::new(
        t2_id.clone(),
        "Aerodynamic",
        TrackSource::local("/music/aerodynamic.flac").expect("valid source"),
    )
    .expect("valid track")
    .with_artist(artist_id.clone())
    .with_album(album_id.clone())
    .with_duration(Duration::from_secs(212))
    .with_track_number(2);

    let t3_id = TrackId::new("trk-digital-love").expect("valid track id");
    let t3 = Track::new(
        t3_id.clone(),
        "Digital Love",
        TrackSource::local("/music/digital_love.flac").expect("valid source"),
    )
    .expect("valid track")
    .with_artist(artist_id.clone())
    .with_album(album_id)
    .with_duration(Duration::from_secs(301))
    .with_track_number(3);

    assert_eq!(t1.title, "One More Time");
    assert_eq!(t2.title, "Aerodynamic");
    assert_eq!(t3.title, "Digital Love");

    // ------------------------------------------------------------------------
    // Step 3: Construct Playlist with Ordered Track References
    // ------------------------------------------------------------------------
    let playlist_id = PlaylistId::new("pl-french-touch").expect("valid playlist id");
    let mut playlist = Playlist::new(playlist_id, "French Touch Classics").expect("valid playlist");
    playlist.push(t1_id.clone());
    playlist.push(t2_id.clone());
    playlist.push(t3_id.clone());
    playlist.push(t1_id.clone()); // duplicate track allowed
    assert_eq!(playlist.len(), 4);
    assert_eq!(playlist.tracks()[0], t1_id);
    assert_eq!(playlist.tracks()[3], t1_id);

    // ------------------------------------------------------------------------
    // Step 4: Create Queue, Add, Insert, and Reorder
    // ------------------------------------------------------------------------
    let mut queue = Queue::new();
    assert!(queue.is_empty());

    let q1 = queue.push(t1_id.clone());
    let q2 = queue.push(t2_id.clone());
    let q3 = queue.push(t3_id.clone());
    assert_eq!(queue.len(), 3);

    // Insert duplicate of t1 at middle position 1
    let q_dup = queue.insert(1, t1_id.clone()).expect("valid insertion");
    assert_eq!(queue.len(), 4);
    assert_eq!(queue.entries()[0].id, q1);
    assert_eq!(queue.entries()[1].id, q_dup);
    assert_eq!(queue.entries()[2].id, q2);
    assert_eq!(queue.entries()[3].id, q3);

    // Reorder: move q3 from position 3 to position 0
    queue.move_entry(3, 0).expect("valid move");
    assert_eq!(queue.entries()[0].id, q3);
    assert_eq!(queue.entries()[1].id, q1);
    assert_eq!(queue.entries()[2].id, q_dup);
    assert_eq!(queue.entries()[3].id, q2);

    // ------------------------------------------------------------------------
    // Step 5: Navigation & Selection
    // ------------------------------------------------------------------------
    let current = queue.select_first().expect("select first");
    assert_eq!(current.id, q3);
    assert_eq!(current.track_id, t3_id);
    assert!(queue.can_advance());
    assert!(!queue.can_retreat());

    // Advance to q1
    let adv1 = queue.advance_next().expect("advance to q1");
    assert_eq!(adv1.id, q1);
    assert!(queue.can_advance());
    assert!(queue.can_retreat());

    // Advance to q_dup
    let adv2 = queue.advance_next().expect("advance to q_dup");
    assert_eq!(adv2.id, q_dup);

    // Advance to q2 (last item)
    let adv3 = queue.advance_next().expect("advance to q2");
    assert_eq!(adv3.id, q2);
    assert!(!queue.can_advance());
    assert!(queue.can_retreat());

    // Advance past end stops (does not wrap)
    assert!(queue.advance_next().is_none());
    assert_eq!(queue.current_entry().expect("still at q2").id, q2);

    // ------------------------------------------------------------------------
    // Step 6: Removing Current Entry & State Handling
    // ------------------------------------------------------------------------
    // Current is q2 (the last item). Removing it moves current to the new last item (q_dup).
    let removed_last = queue.remove_by_id(&q2).expect("remove current q2");
    assert_eq!(removed_last.id, q2);
    assert_eq!(queue.len(), 3);
    assert_eq!(queue.current_entry().expect("moved to q_dup").id, q_dup);

    // Now current is q_dup (middle item, index 2). Removing it advances current to next (none, since index 2 was last).
    // Let's set current to q1 (index 1), then remove q1. Current should advance to q_dup (new index 1).
    queue.set_current_entry(&q1).expect("set to q1");
    assert_eq!(queue.current_index(), Some(1));
    let removed_mid = queue.remove_by_id(&q1).expect("remove middle q1");
    assert_eq!(removed_mid.id, q1);
    assert_eq!(queue.current_entry().expect("advanced to q_dup").id, q_dup);
    assert_eq!(queue.len(), 2);

    // ------------------------------------------------------------------------
    // Step 7: Clear Queue and Verify Resulting State
    // ------------------------------------------------------------------------
    queue.clear();
    assert!(queue.is_empty());
    assert_eq!(queue.len(), 0);
    assert!(queue.current_entry().is_none());
    assert!(queue.current_index().is_none());
    assert!(!queue.can_advance());
    assert!(!queue.can_retreat());

    // ------------------------------------------------------------------------
    // Step 8: Strong Exception Safety on Invalid Operations
    // ------------------------------------------------------------------------
    // Invalid insertion position returns typed error and leaves queue unchanged
    let err = queue.insert(5, t1_id.clone()).unwrap_err();
    assert_eq!(
        err,
        QueueError::InvalidPosition {
            position: 5,
            len: 0
        }
    );
    assert!(queue.is_empty());

    // Invalid removal by missing ID fails safely
    let missing_id = sonar::domain::QueueEntryId::sequential(999);
    let err = queue.remove_by_id(&missing_id).unwrap_err();
    assert_eq!(
        err,
        QueueError::EntryNotFound {
            entry_id: "qentry-999".to_string()
        }
    );

    // ------------------------------------------------------------------------
    // Step 9: Playback Domain State Integration
    // ------------------------------------------------------------------------
    let mut playback_ctx = PlaybackContext::empty();
    assert_eq!(playback_ctx.state(), PlaybackDomainState::Empty);

    playback_ctx
        .handle_event(PlaybackTransitionEvent::TrackSelected(t1_id.clone()))
        .expect("select track");
    assert_eq!(playback_ctx.state(), PlaybackDomainState::Ready);
    assert_eq!(playback_ctx.current_track(), Some(&t1_id));

    playback_ctx
        .handle_event(PlaybackTransitionEvent::Play)
        .expect("play");
    assert_eq!(playback_ctx.state(), PlaybackDomainState::Playing);

    playback_ctx
        .handle_event(PlaybackTransitionEvent::Pause)
        .expect("pause");
    assert_eq!(playback_ctx.state(), PlaybackDomainState::Paused);

    playback_ctx
        .handle_event(PlaybackTransitionEvent::Stop)
        .expect("stop");
    assert_eq!(playback_ctx.state(), PlaybackDomainState::Stopped);

    playback_ctx
        .handle_event(PlaybackTransitionEvent::TrackUnloaded)
        .expect("unload");
    assert_eq!(playback_ctx.state(), PlaybackDomainState::Empty);
    assert!(playback_ctx.current_track().is_none());
}
