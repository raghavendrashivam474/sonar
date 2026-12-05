//! # SONAR — Library Application Service
//!
//! Orchestrates filesystem discovery, container metadata extraction, and
//! in-memory index reconciliation into a unified, thread-safe application service.
//!
//! Strictly decoupled from real-time audio playback execution.

use crate::domain::identifiers::{AlbumId, ArtistId, TrackId};
use crate::domain::{Album, Artist, Track};
use crate::library::discovery::{discover_audio_files, DiscoveryError, DiscoveryResult};
use crate::library::index::{LibraryIndex, LibraryIndexError};
use crate::library::metadata::extract_file_metadata;
use std::fmt;
use std::path::Path;
use std::sync::{Arc, RwLock};
use std::time::Instant;

/// Errors produced during library application operations.
#[derive(Debug)]
pub enum LibraryServiceError {
    /// Filesystem discovery failure.
    Discovery(DiscoveryError),
    /// Index mutation or invariant failure.
    Index(LibraryIndexError),
    /// Internal synchronization lock poisoned.
    LockPoisoned,
}

impl fmt::Display for LibraryServiceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Discovery(e) => write!(f, "Library discovery error: {e}"),
            Self::Index(e) => write!(f, "Library index error: {e}"),
            Self::LockPoisoned => write!(f, "Library internal lock poisoned"),
        }
    }
}

impl std::error::Error for LibraryServiceError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Discovery(e) => Some(e),
            Self::Index(e) => Some(e),
            Self::LockPoisoned => None,
        }
    }
}

impl From<DiscoveryError> for LibraryServiceError {
    fn from(e: DiscoveryError) -> Self {
        Self::Discovery(e)
    }
}

impl From<LibraryIndexError> for LibraryServiceError {
    fn from(e: LibraryIndexError) -> Self {
        Self::Index(e)
    }
}

/// Telemetry summary returned upon completing a directory scan and reconciliation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LibraryScanSummary {
    /// Normalized root path that was scanned.
    pub scanned_root: String,
    /// Number of supported audio files discovered on disk.
    pub files_discovered: usize,
    /// Number of files successfully parsed for metadata.
    pub files_extracted: usize,
    /// Number of files whose metadata extraction failed.
    pub extraction_failures: usize,
    /// Number of new tracks added to the index.
    pub tracks_added: usize,
    /// Number of existing tracks updated with fresh metadata or origins.
    pub tracks_updated: usize,
    /// Number of tracks removed from the index because their files no longer exist.
    pub tracks_removed: usize,
    /// Total tracks now in index.
    pub total_tracks: usize,
    /// Total albums now in index.
    pub total_albums: usize,
    /// Total artists now in index.
    pub total_artists: usize,
    /// Total elapsed time in milliseconds for scan + extraction + reconciliation.
    pub duration_ms: u64,
}

/// Application service orchestrating the library index, scanning, and queries.
#[derive(Clone, Default)]
pub struct LibraryService {
    index: Arc<RwLock<LibraryIndex>>,
}

impl LibraryService {
    /// Creates a new, empty [LibraryService].
    #[must_use]
    pub fn new() -> Self {
        Self {
            index: Arc::new(RwLock::new(LibraryIndex::new())),
        }
    }

    /// Accessor to the shared thread-safe index handle.
    #[must_use]
    pub fn index_handle(&self) -> Arc<RwLock<LibraryIndex>> {
        Arc::clone(&self.index)
    }

    /// Scans a root directory, extracts metadata from all discovered audio files,
    /// and performs staged atomic reconciliation against the library index.
    ///
    /// This method is computationally intensive and should be run on a background
    /// thread to avoid blocking real-time actors or UI bridges.
    pub fn scan_directory(&self, path: &Path) -> Result<LibraryScanSummary, LibraryServiceError> {
        let start_time = Instant::now();

        // 1. Filesystem discovery
        let discovery: DiscoveryResult = discover_audio_files(path)?;

        // 2. Metadata extraction
        let mut extracted = Vec::with_capacity(discovery.discovered_files.len());
        let mut failures = Vec::new();

        for file in discovery.discovered_files.clone() {
            let path_str = file.normalized_path.clone();
            match extract_file_metadata(file) {
                Ok(item) => extracted.push(item),
                Err(_) => failures.push(path_str),
            }
        }

        let files_extracted = extracted.len();
        let extraction_failures = failures.len();

        // 3. Staged atomic reconciliation
        let (report, total_tracks, total_albums, total_artists) = {
            let mut index_guard = self
                .index
                .write()
                .map_err(|_| LibraryServiceError::LockPoisoned)?;
            let rep = index_guard.reconcile(&discovery, extracted, &failures)?;
            (
                rep,
                index_guard.track_count(),
                index_guard.album_count(),
                index_guard.artist_count(),
            )
        };

        let elapsed = start_time.elapsed().as_millis() as u64;

        Ok(LibraryScanSummary {
            scanned_root: discovery.normalized_root,
            files_discovered: discovery.stats.audio_files_discovered,
            files_extracted,
            extraction_failures,
            tracks_added: report.tracks_added,
            tracks_updated: report.tracks_updated,
            tracks_removed: report.tracks_removed,
            total_tracks,
            total_albums,
            total_artists,
            duration_ms: elapsed,
        })
    }

    /// Retrieves an owned clone of a track by ID.
    pub fn track(&self, id: &TrackId) -> Option<Track> {
        let guard = self.index.read().ok()?;
        guard.track(id).cloned()
    }

    /// Retrieves an owned clone of an artist by ID.
    pub fn artist(&self, id: &ArtistId) -> Option<Artist> {
        let guard = self.index.read().ok()?;
        guard.artist(id).cloned()
    }

    /// Retrieves an owned clone of an album by ID.
    pub fn album(&self, id: &AlbumId) -> Option<Album> {
        let guard = self.index.read().ok()?;
        guard.album(id).cloned()
    }

    /// Retrieves all tracks currently indexed, sorted by deterministic title order.
    pub fn tracks(&self) -> Vec<Track> {
        self.index
            .read()
            .map(|g| g.tracks().into_iter().cloned().collect())
            .unwrap_or_default()
    }

    /// Retrieves all artists currently indexed, sorted alphabetically.
    pub fn artists(&self) -> Vec<Artist> {
        self.index
            .read()
            .map(|g| g.artists().into_iter().cloned().collect())
            .unwrap_or_default()
    }

    /// Retrieves all albums currently indexed, sorted alphabetically by title.
    pub fn albums(&self) -> Vec<Album> {
        self.index
            .read()
            .map(|g| g.albums().into_iter().cloned().collect())
            .unwrap_or_default()
    }

    /// Retrieves all tracks associated with a specific artist.
    pub fn tracks_by_artist(&self, artist_id: &ArtistId) -> Vec<Track> {
        self.index
            .read()
            .map(|g| g.tracks_by_artist(artist_id).into_iter().cloned().collect())
            .unwrap_or_default()
    }

    /// Retrieves all tracks in an album, sorted in natural track number order.
    pub fn tracks_by_album(&self, album_id: &AlbumId) -> Vec<Track> {
        self.index
            .read()
            .map(|g| g.tracks_by_album(album_id).into_iter().cloned().collect())
            .unwrap_or_default()
    }

    /// Retrieves all albums associated with a specific artist.
    pub fn albums_by_artist(&self, artist_id: &ArtistId) -> Vec<Album> {
        self.index
            .read()
            .map(|g| g.albums_by_artist(artist_id).into_iter().cloned().collect())
            .unwrap_or_default()
    }

    /// Performs fuzzy/sub-string search across tracks, albums, and artists.
    pub fn search(&self, query: &str) -> Vec<Track> {
        self.index
            .read()
            .map(|g| g.search(query).into_iter().cloned().collect())
            .unwrap_or_default()
    }

    /// Returns the total count of indexed tracks.
    pub fn track_count(&self) -> usize {
        self.index.read().map(|g| g.track_count()).unwrap_or(0)
    }

    /// Returns the total count of indexed albums.
    pub fn album_count(&self) -> usize {
        self.index.read().map(|g| g.album_count()).unwrap_or(0)
    }

    /// Returns the total count of indexed artists.
    pub fn artist_count(&self) -> usize {
        self.index.read().map(|g| g.artist_count()).unwrap_or(0)
    }

    /// Validates all bidirectional relational invariants of the underlying index.
    pub fn verify_invariants(&self) -> Result<(), LibraryIndexError> {
        let guard = self
            .index
            .read()
            .map_err(|_| LibraryIndexError::InvariantViolation("Lock poisoned".to_string()))?;
        guard.verify_invariants()
    }
}
