//! # SONAR — Audio Output Engine Errors
//!
//! Application-owned error boundary for real-time audio output and CPAL stream
//! initialization failures.

use std::fmt;

/// Errors produced by the audio output subsystem.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OutputError {
    /// No default or specified audio output device was found.
    NoDeviceAvailable,
    /// The output device does not support any compatible stream configurations.
    UnsupportedConfiguration(String),
    /// Building the CPAL output stream failed.
    StreamBuildFailed(String),
    /// Starting or pausing the CPAL output stream failed.
    StreamControlFailed(String),
    /// An unexpected device disconnection or hardware error occurred during playback.
    DeviceError(String),
}

impl fmt::Display for OutputError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoDeviceAvailable => write!(f, "No audio output device available"),
            Self::UnsupportedConfiguration(msg) => {
                write!(f, "Unsupported stream configuration: {msg}")
            }
            Self::StreamBuildFailed(msg) => write!(f, "Failed to build audio output stream: {msg}"),
            Self::StreamControlFailed(msg) => {
                write!(f, "Failed to control audio stream playback: {msg}")
            }
            Self::DeviceError(msg) => write!(f, "Audio device error: {msg}"),
        }
    }
}

impl std::error::Error for OutputError {}
