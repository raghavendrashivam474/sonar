//! # SONAR — Core Library
//!
//! Performance-oriented, keyboard-driven terminal music player.
//!
//! Sprint S1 establishes the foundational package layout, engineering
//! standards, and verification harness. Audio decoding, output streams,
//! real-time FFT, and terminal rendering are scheduled in subsequent sprints.

/// Current operational sprint of the SONAR engine.
pub const SPRINT_ID: &str = "SONAR-S1";

/// SONAR package version string.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Returns the formatted banner identifying SONAR and its engine state.
#[must_use]
pub fn banner() -> String {
    format!(
        "SONAR v{} [{}] — Performance Terminal Music Player\nStatus: Engineering Foundation Operational",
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
