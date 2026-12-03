//! # SONAR — Bridge Public API
//!
//! Application-facing entry points exposed to Flutter through FRB v2.
//! Designed in strict conformance with `APPLICATION-CONTRACT.md` and `BRIDGE-CONTRACT.md`.

use crate::bridge::dto::{PlaybackSnapshotDto, VisualizerFrameDto};
use crate::bridge::service::BridgeService;
use crate::playback::PlaybackCommand;
use flutter_rust_bridge::frb;

/// Returns the operational SONAR engine and bridge version string.
#[frb(sync)]
pub fn bridge_version() -> String {
    format!("{} [Bridge: FRB v2.13.0]", crate::banner())
}

/// Initializes the SONAR audio engine and bridge coordinator.
/// Safe to call multiple times (idempotent).
#[frb(sync)]
pub fn bridge_init() -> Result<bool, String> {
    let _ = BridgeService::get_or_init();
    Ok(true)
}

/// Loads a local audio file and returns its initial playback snapshot.
pub fn bridge_load_file(path: String) -> Result<PlaybackSnapshotDto, String> {
    let service = BridgeService::get_or_init();
    service.load_file(&path)
}

/// Starts or resumes audio playback.
pub fn bridge_play() -> Result<(), String> {
    let service = BridgeService::get_or_init();
    service.execute(PlaybackCommand::Play)
}

/// Pauses active audio rendering.
pub fn bridge_pause() -> Result<(), String> {
    let service = BridgeService::get_or_init();
    service.execute(PlaybackCommand::Pause)
}

/// Toggles between Play and Pause states.
pub fn bridge_toggle_play_pause() -> Result<(), String> {
    let service = BridgeService::get_or_init();
    service.execute(PlaybackCommand::TogglePlayPause)
}

/// Stops playback and resets stream position.
pub fn bridge_stop() -> Result<(), String> {
    let service = BridgeService::get_or_init();
    service.execute(PlaybackCommand::Stop)
}

/// Sets output volume multiplier (`0.0..=1.0`).
pub fn bridge_set_volume(volume: f32) -> Result<(), String> {
    let service = BridgeService::get_or_init();
    service.execute(PlaybackCommand::SetVolume(volume.clamp(0.0, 1.0)))
}

/// Toggles audio output mute state.
pub fn bridge_toggle_mute() -> Result<(), String> {
    let service = BridgeService::get_or_init();
    service.execute(PlaybackCommand::ToggleMute)
}

/// Retrieves an instantaneous non-blocking snapshot of playback state.
#[frb(sync)]
pub fn bridge_get_snapshot() -> PlaybackSnapshotDto {
    let service = BridgeService::get_or_init();
    service.get_snapshot()
}

/// Retrieves the current 24-bin logarithmic visualizer frame.
/// Zero raw PCM samples cross this boundary.
#[frb(sync)]
pub fn bridge_get_visualizer_frame() -> VisualizerFrameDto {
    let service = BridgeService::get_or_init();
    service.get_visualizer_frame()
}

/// Gracefully terminates worker threads and releases audio streams.
pub fn bridge_shutdown() -> Result<(), String> {
    let service = BridgeService::get_or_init();
    service.shutdown()
}
