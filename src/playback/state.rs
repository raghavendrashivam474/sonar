//! # SONAR — Playback Engine State Models
//!
//! Defines the formal playback state machine and lightweight snapshot types
//! used by the UI and diagnostics to inspect playback progress safely.

use crate::decoder::AudioFileMetadata;
use std::fmt;
use std::time::Duration;

/// High-level lifecycle states of the SONAR audio playback engine.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PlaybackState {
    /// No audio track is loaded.
    Empty,
    /// An audio file is currently being probed and initialized.
    Loading,
    /// Track loaded and audio output configured; ready to play.
    Ready,
    /// Active playback; decoder worker and audio output stream running.
    Playing,
    /// Audio stream paused; playback position and buffer state preserved.
    Paused,
    /// Playback explicitly stopped; position reset and worker terminated.
    Stopped,
    /// Stream reached authoritative decoder EOF and all buffered samples drained.
    Completed,
    /// Playback or decoding failed with an error message.
    Error(String),
}

impl fmt::Display for PlaybackState {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Empty => write!(f, "Empty"),
            Self::Loading => write!(f, "Loading"),
            Self::Ready => write!(f, "Ready"),
            Self::Playing => write!(f, "Playing"),
            Self::Paused => write!(f, "Paused"),
            Self::Stopped => write!(f, "Stopped"),
            Self::Completed => write!(f, "Completed"),
            Self::Error(msg) => write!(f, "Error: {msg}"),
        }
    }
}

/// Thread-safe point-in-time snapshot of the playback engine's status.
#[derive(Debug, Clone)]
pub struct PlaybackSnapshot {
    /// Active playback state.
    pub state: PlaybackState,
    /// Track metadata if a track is currently loaded.
    pub metadata: Option<AudioFileMetadata>,
    /// Elapsed playback duration calculated from rendered frames.
    pub elapsed: Duration,
    /// Estimated total duration from track metadata, if available.
    pub total_duration: Option<Duration>,
    /// Current output volume (`0.0..=1.0`).
    pub volume: f32,
    /// Whether audio output is currently muted.
    pub is_muted: bool,
    /// Human-readable active audio device name.
    pub device_name: String,
    /// Cumulative underrun count.
    pub underruns: u64,
}

impl PlaybackSnapshot {
    /// Constructs an empty initial snapshot.
    #[must_use]
    pub fn empty() -> Self {
        Self {
            state: PlaybackState::Empty,
            metadata: None,
            elapsed: Duration::ZERO,
            total_duration: None,
            volume: 1.0,
            is_muted: false,
            device_name: "None".to_string(),
            underruns: 0,
        }
    }

    /// Computes playback progress ratio (`0.0..=1.0`).
    #[must_use]
    pub fn progress_ratio(&self) -> f64 {
        match self.total_duration {
            Some(total) if total.as_secs_f64() > 0.0 => {
                (self.elapsed.as_secs_f64() / total.as_secs_f64()).clamp(0.0, 1.0)
            }
            _ => 0.0,
        }
    }
}
