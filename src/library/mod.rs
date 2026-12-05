//! # SONAR — Audio Library Subsystem
//!
//! Provides local audio file discovery, metadata extraction, and in-memory
//! library indexing. Strictly isolated from the real-time audio callback
//! and playback execution engine.

pub mod discovery;
pub mod metadata;

pub use discovery::{
    discover_audio_files, normalize_lexical_path, normalize_path, DiscoveredAudioFile,
    DiscoveryCompletionStatus, DiscoveryError, DiscoveryIssue, DiscoveryIssueKind, DiscoveryResult,
    DiscoveryStats, SupportedAudioFormat,
};

pub use metadata::{extract_file_metadata, ExtractedFileMetadata, MetadataExtractionError};
