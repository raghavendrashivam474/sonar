//! # SONAR — Core Library
//!
//! Performance-oriented, keyboard-driven terminal music player.
//!
//! Sprint S1 established the foundational package layout, engineering
//! standards, and verification harness.
//!
//! Sprint S2 introduces audio host and device discovery, configuration
//! inspection, and diagnostic reporting.
//!
//! Sprint S3 introduces audio file decoding and PCM pipeline via Symphonia.

pub mod audio;
#[cfg(feature = "flutter")]
pub mod bridge;
#[cfg(feature = "cli")]
pub mod cli;
pub mod decoder;
pub mod diagnostics;
pub mod domain;
pub mod output;
pub mod pipeline;
pub mod playback;
#[cfg(feature = "tui")]
pub mod tui;
pub mod visualization;

#[cfg(feature = "flutter")]
mod frb_generated;

/// Current operational sprint of the SONAR engine.
pub const SPRINT_ID: &str = "SONAR-S6.0.3";

/// SONAR package version string.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Returns the formatted banner identifying SONAR and its engine state.
#[must_use]
pub fn banner() -> String {
    format!(
        "SONAR v{} [{}] — Performance Terminal Music Player\nStatus: Realtime Audio Playback & Terminal Experience Operational",
        VERSION, SPRINT_ID
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_version_not_empty() {
        assert!(!VERSION.is_empty());
    }

    #[test]
    fn test_banner_content() {
        let b = banner();
        assert!(b.contains("SONAR"));
        assert!(b.contains(VERSION));
        assert!(b.contains(SPRINT_ID));
    }
}
