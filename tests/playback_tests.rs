//! # SONAR — Playback Engine Integration Tests (S4)
//!
//! Comprehensive multi-format playback, lifecycle, volume, and underrun tests
//! running hardware-independently using MockAudioSink and deterministic test fixtures.

use sonar::decoder::{open_decoder, AudioDecoder};
use sonar::output::stream::MockAudioSink;
use sonar::playback::{PlaybackCommand, PlaybackController, PlaybackDataSource, PlaybackState};
use sonar::visualization::SpectrumAnalyzer;
use std::path::Path;
use std::thread;
use std::time::Duration;

#[test]
fn test_multiformat_playback_lifecycle_with_mock_sink() {
    let fixtures = [
        "tests/fixtures/sample.wav",
        "tests/fixtures/sample.flac",
        "tests/fixtures/sample.ogg",
        "tests/fixtures/sample.mp3",
    ];

    for fixture_path in &fixtures {
        let path = Path::new(fixture_path);
        let decoder = open_decoder(path)
            .unwrap_or_else(|e| panic!("Failed to open decoder for {fixture_path}: {e}"));

        let format = decoder.format().clone();
        let sink = Box::new(MockAudioSink::new(format, 0.8));

        let mut controller = PlaybackController::new(0.8);
        controller.load_custom(Box::new(decoder), sink);

        assert_eq!(
            controller.snapshot().state,
            PlaybackState::Ready,
            "Failed ready state for {fixture_path}"
        );

        // Play
        controller.execute(PlaybackCommand::Play).unwrap();
        assert_eq!(
            controller.snapshot().state,
            PlaybackState::Playing,
            "Failed playing state for {fixture_path}"
        );

        // Pause
        controller.execute(PlaybackCommand::Pause).unwrap();
        assert_eq!(
            controller.snapshot().state,
            PlaybackState::Paused,
            "Failed paused state for {fixture_path}"
        );

        // Resume
        controller.execute(PlaybackCommand::Play).unwrap();
        assert_eq!(
            controller.snapshot().state,
            PlaybackState::Playing,
            "Failed resume playing state for {fixture_path}"
        );

        // Volume adjustments
        controller.execute(PlaybackCommand::VolumeUp(0.1)).unwrap();
        assert!((controller.snapshot().volume - 0.9).abs() < 1e-4);

        controller
            .execute(PlaybackCommand::VolumeDown(0.2))
            .unwrap();
        assert!((controller.snapshot().volume - 0.7).abs() < 1e-4);

        controller.execute(PlaybackCommand::ToggleMute).unwrap();
        assert!(controller.snapshot().is_muted);

        controller.execute(PlaybackCommand::ToggleMute).unwrap();
        assert!(!controller.snapshot().is_muted);

        // Stop
        controller.execute(PlaybackCommand::Stop).unwrap();
        assert_eq!(
            controller.snapshot().state,
            PlaybackState::Stopped,
            "Failed stopped state for {fixture_path}"
        );
    }
}

#[test]
fn test_playback_with_spectrum_analysis_tap() {
    let (analyzer, viz_tx) = SpectrumAnalyzer::spawn();
    let path = Path::new("tests/fixtures/sample.wav");
    let decoder = open_decoder(path).expect("Failed to open WAV fixture");
    let format = decoder.format().clone();
    let sink = Box::new(MockAudioSink::new(format, 1.0));

    let mut controller = PlaybackController::new(1.0);
    controller.set_analysis_sender(viz_tx);
    controller.load_custom(Box::new(decoder), sink);

    controller.execute(PlaybackCommand::Play).unwrap();

    // Allow worker thread to push samples to visualization tap
    thread::sleep(Duration::from_millis(60));

    let bars = analyzer.state.get_bars();
    assert_eq!(bars.len(), sonar::visualization::SPECTRUM_BARS);

    // Audio contains 440 Hz tone, so at least some frequency bars must have non-zero energy
    let energy_sum: f32 = bars.iter().sum();
    assert!(
        energy_sum > 0.0,
        "Spectrum analyzer did not register audio energy from 440Hz tone"
    );

    controller.execute(PlaybackCommand::Shutdown).unwrap();
}

#[test]
fn test_device_volume_clamping() {
    let mut controller = PlaybackController::new(0.5);
    controller.execute(PlaybackCommand::SetVolume(1.5)).unwrap();
    assert_eq!(controller.snapshot().volume, 1.0);

    controller
        .execute(PlaybackCommand::SetVolume(-0.5))
        .unwrap();
    assert_eq!(controller.snapshot().volume, 0.0);
}
