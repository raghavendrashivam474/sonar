//! # SONAR — Playback Engine Commands
//!
//! Control commands dispatched by the CLI or Terminal UI to the [`PlaybackController`].

use std::path::PathBuf;

/// Commands accepted by the playback engine.
#[derive(Debug, Clone, PartialEq)]
pub enum PlaybackCommand {
    /// Load an audio file from disk.
    Load(PathBuf),
    /// Start or resume audio playback.
    Play,
    /// Pause active playback.
    Pause,
    /// Toggle between Play and Pause.
    TogglePlayPause,
    /// Stop playback and reset stream position.
    Stop,
    /// Set volume multiplier (`0.0..=1.0`).
    SetVolume(f32),
    /// Increase volume by the given delta (e.g., +0.05).
    VolumeUp(f32),
    /// Decrease volume by the given delta (e.g., -0.05).
    VolumeDown(f32),
    /// Toggle audio mute state.
    ToggleMute,
    /// Gracefully shutdown worker threads and release audio streams.
    Shutdown,
}
