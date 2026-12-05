//! # SONAR — Audio Library Subsystem
//!
//! Provides local audio file discovery, metadata extraction, and in-memory
//! library indexing. Strictly isolated from the real-time audio callback
//! and playback execution engine.

pub mod discovery;
pub mod index;
pub mod metadata;

pub use discovery::{
    discover_audio_files, normalize_lexical_path, normalize_path, DiscoveredAudioFile,
    DiscoveryCompletionStatus, DiscoveryError, DiscoveryIssue, DiscoveryIssueKind, DiscoveryResult,
    DiscoveryStats, SupportedAudioFormat,
};
pub use index::{
    DiscoveryOrigin, LibraryIndex, LibraryIndexError, MetadataProvenance, ProvenancedField,
    ReconciliationReport, UpsertTrackResult,
};
pub use metadata::{extract_file_metadata, ExtractedFileMetadata, MetadataExtractionError};
