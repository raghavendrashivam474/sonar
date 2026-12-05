//! # SONAR — Application Playback Orchestration Integration Tests (S6.2)
//!
//! Validates end-to-end orchestration across Domain Queue, PlaybackContext,
//! and PlaybackController execution:
//! - Queue selection and playback start.
//! - Non-wrapping manual Next and Previous navigation.
//! - Automatic track advancement upon buffer completion.
//! - Safe state reconciliation when removing active entry.
//! - Clear queue safety.
//! - Duplicate track identity retention.
//! - Deterministic hardware-independent execution using MockAudioSink and DummyDecoder.

use sonar::application::PlaybackCoordinator;
use sonar::decoder::{
    AudioDecoder, AudioFileMetadata, AudioTags, CodecType, ContainerType, PcmChunk, PcmFormat,
    TrackInfo,
};
use sonar::domain::identifiers::TrackId;
use sonar::domain::playback::PlaybackDomainState;
use sonar::domain::track::{Track, TrackSource};
use sonar::output::stream::MockAudioSink;
use sonar::playback::{PlaybackController, PlaybackState};
use std::time::Duration;

struct DummyTestDecoder {
    format: PcmFormat,
    metadata: AudioFileMetadata,
    chunks: Vec<PcmChunk>,
    index: usize,
}

impl AudioDecoder for DummyTestDecoder {
    fn format(&self) -> &PcmFormat {
        &self.format
    }
    fn metadata(&self) -> &AudioFileMetadata {
        &self.metadata
    }
    fn total_frames(&self) -> Option<u64> {
        self.metadata.total_frames
    }
    fn next_chunk(&mut self) -> Result<Option<PcmChunk>, sonar::decoder::DecoderError> {
        if self.index < self.chunks.len() {
            let chunk = self.chunks[self.index].clone();
            self.index += 1;
            Ok(Some(chunk))
        } else {
            Ok(None)
        }
    }
}

fn create_dummy_decoder(path: &str, duration_secs: f64) -> Box<dyn AudioDecoder + Send> {
    let fmt = PcmFormat::new(44100, 2);
    let meta = AudioFileMetadata {
        file_path: path.to_string(),
        container: ContainerType::Wav,
        track: TrackInfo {
            track_index: 0,
            codec: CodecType::Pcm,
            sample_rate: 44100,
            channels: 2,
            bit_depth: Some(16),
            channel_layout: Some("Stereo".to_string()),
        },
        tags: AudioTags {
            title: Some(path.to_string()),
            artist: Some("Test Artist".to_string()),
            album: Some("Test Album".to_string()),
            ..Default::default()
        },
        duration_seconds: Some(duration_secs),
        total_frames: Some((duration_secs * 44100.0) as u64),
    };
    let chunk = PcmChunk::new(fmt.clone(), vec![0.05; 1024], 512, 0).unwrap();
    Box::new(DummyTestDecoder {
        format: fmt,
        metadata: meta,
        chunks: vec![chunk],
        index: 0,
    })
}

fn make_test_track(id: &str, title: &str, path: &str) -> Track {
    Track::new(
        TrackId::new(id).unwrap(),
        title,
        TrackSource::local(path).unwrap(),
    )
    .unwrap()
}

#[test]
fn test_orchestration_queue_population_and_duplicate_identity() {
    let controller = PlaybackController::new_mock(0.8);
    let mut coord = PlaybackCoordinator::new(controller);
    let t1 = make_test_track(
        "trk-01",
        "Daft Punk - Aerodynamic",
        "tests/fixtures/sample.wav",
    );
    let q1 = coord.push_track(t1.clone());
    let q2 = coord.push_track(t1.clone());

    // Identity rule: distinct QueueEntryIds despite identical TrackId
    assert_ne!(q1, q2);
    let snap = coord.queue_snapshot();
    assert_eq!(snap.total_tracks, 2);
    assert_eq!(snap.entries[0].id, q1);
    assert_eq!(snap.entries[1].id, q2);
    assert_eq!(snap.entries[0].track.title, "Daft Punk - Aerodynamic");
    assert_eq!(snap.entries[1].track.title, "Daft Punk - Aerodynamic");
}

#[test]
fn test_orchestration_custom_load_and_playback_transitions() {
    let controller = PlaybackController::new_mock(0.8);
    let mut coord = PlaybackCoordinator::new(controller);
    let t1 = make_test_track("trk-01", "Track 1", "dummy1.wav");
    let q1 = coord.push_track(t1);

    let decoder = create_dummy_decoder("dummy1.wav", 1.0);
    let sink = Box::new(MockAudioSink::new(PcmFormat::new(44100, 2), 0.8));
    coord
        .load_custom_entry(&q1, decoder, sink)
        .expect("Custom load succeeds");

    assert_eq!(coord.playback_snapshot().state, PlaybackState::Ready);
    assert_eq!(coord.playback_context().state(), PlaybackDomainState::Ready);

    // Play
    coord.play().expect("Play succeeds");
    assert_eq!(coord.playback_snapshot().state, PlaybackState::Playing);
    assert_eq!(
        coord.playback_context().state(),
        PlaybackDomainState::Playing
    );

    // Pause
    coord.pause().expect("Pause succeeds");
    assert_eq!(coord.playback_snapshot().state, PlaybackState::Paused);
    assert_eq!(
        coord.playback_context().state(),
        PlaybackDomainState::Paused
    );

    // Resume via toggle
    coord.toggle_play_pause().expect("Toggle resumes");
    assert_eq!(coord.playback_snapshot().state, PlaybackState::Playing);

    // Stop
    coord.stop();
    assert_eq!(coord.playback_snapshot().state, PlaybackState::Stopped);
    assert_eq!(
        coord.playback_context().state(),
        PlaybackDomainState::Stopped
    );
}

#[test]
fn test_orchestration_navigation_boundaries_no_wraparound() {
    let controller = PlaybackController::new_mock(0.8);
    let mut coord = PlaybackCoordinator::new(controller);
    let t1 = make_test_track("trk-01", "Track 1", "tests/fixtures/sample.wav");
    let t2 = make_test_track("trk-02", "Track 2", "tests/fixtures/sample.flac");
    let q1 = coord.push_track(t1);
    let _q2 = coord.push_track(t2);

    // Selecting first
    coord.play_entry(&q1).expect("Plays first entry");
    let snap = coord.queue_snapshot();
    assert!(snap.can_advance);
    assert!(!snap.can_retreat);

    // Retreat at first entry must fail without wraparound
    assert!(coord.previous().is_err());
    assert_eq!(coord.queue_snapshot().current_index, Some(0));

    // Advance to second entry
    coord.next().expect("Advances to second entry");
    let snap2 = coord.queue_snapshot();
    assert_eq!(snap2.current_index, Some(1));
    assert!(!snap2.can_advance);
    assert!(snap2.can_retreat);

    // Advance at last entry must fail without wraparound
    assert!(coord.next().is_err());
    assert_eq!(coord.queue_snapshot().current_index, Some(1));
}

#[test]
fn test_orchestration_automatic_advancement_on_stream_drain() {
    let controller = PlaybackController::new_mock(0.8);
    let mut coord = PlaybackCoordinator::new(controller);
    let t1 = make_test_track("trk-01", "Track 1", "tests/fixtures/sample.wav");
    let t2 = make_test_track("trk-02", "Track 2", "tests/fixtures/sample.flac");
    let q1 = coord.push_track(t1);
    let q2 = coord.push_track(t2);

    coord.play_entry(&q1).expect("Plays track 1");
    assert_eq!(coord.queue_snapshot().current_entry_id, Some(q1));

    // Simulate completion of track 1 by triggering update_lifecycle after buffer drains
    // Wait for the short test fixture sample.wav to finish decoding and draining:
    for _ in 0..100 {
        coord.update_lifecycle();
        if coord.queue_snapshot().current_entry_id == Some(q2.clone()) {
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
    }

    // Verify it automatically moved to track 2
    let snap = coord.queue_snapshot();
    assert_eq!(snap.current_entry_id, Some(q2));
    assert_eq!(snap.current_index, Some(1));
}

#[test]
fn test_orchestration_remove_active_entry_and_clear_queue() {
    let controller = PlaybackController::new_mock(0.8);
    let mut coord = PlaybackCoordinator::new(controller);
    let t1 = make_test_track("trk-01", "Track 1", "tests/fixtures/sample.wav");
    let t2 = make_test_track("trk-02", "Track 2", "tests/fixtures/sample.flac");
    let q1 = coord.push_track(t1);
    let q2 = coord.push_track(t2);

    coord.play_entry(&q1).expect("Plays track 1");
    assert_eq!(coord.queue_snapshot().current_entry_id, Some(q1.clone()));

    // Removing current entry q1 should automatically focus and play q2
    coord.remove_entry(&q1).expect("Removes current entry");
    let snap = coord.queue_snapshot();
    assert_eq!(snap.total_tracks, 1);
    assert_eq!(snap.current_entry_id, Some(q2.clone()));

    // Clearing queue should stop audio and reset context to Empty
    coord.clear_queue();
    let clear_snap = coord.queue_snapshot();
    assert_eq!(clear_snap.total_tracks, 0);
    assert_eq!(clear_snap.current_entry_id, None);
    assert_eq!(coord.playback_context().state(), PlaybackDomainState::Empty);
    assert_eq!(coord.playback_snapshot().state, PlaybackState::Stopped);
}
