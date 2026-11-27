//! # SONAR — Audio Subsystem Layer
//!
//! Provides hardware-independent audio abstractions, host and device discovery,
//! configuration inspection, and error handling over system audio backends (WASAPI).

pub mod config;
pub mod device;
pub mod host;

use std::fmt;

/// Domain errors encountered during audio host and device interactions.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AudioError {
    /// Specified audio host is unavailable or failed to initialize.
    HostUnavailable(String),
    /// System default audio output device could not be resolved.
    NoDefaultDevice,
    /// An error occurred while enumerating audio devices.
    DeviceEnumerationError(String),
    /// An error occurred while querying device metadata.
    DeviceMetadataError(String),
    /// An error occurred while querying supported stream configurations.
    ConfigurationError(String),
    /// Backend-specific failure.
    BackendError(String),
}

impl fmt::Display for AudioError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::HostUnavailable(msg) => write!(f, "Audio host unavailable: {msg}"),
            Self::NoDefaultDevice => write!(f, "No default audio output device available"),
            Self::DeviceEnumerationError(msg) => write!(f, "Device enumeration failure: {msg}"),
            Self::DeviceMetadataError(msg) => write!(f, "Device metadata query failure: {msg}"),
            Self::ConfigurationError(msg) => write!(f, "Stream configuration failure: {msg}"),
            Self::BackendError(msg) => write!(f, "Audio backend error: {msg}"),
        }
    }
}

impl std::error::Error for AudioError {}
