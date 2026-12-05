//! # SONAR — In-Memory Library Index (S6.3 Phase 5)
//!
//! Provides the canonical in-memory index for local music collections,
//! managing entities (`Track`, `Album`, `Artist`), bidirectional referential
//! consistency, path-level discovery origin tracking, field-level metadata
//! provenance, deterministic search/browsing, and staged transactional
//! reconciliation.
//!
//! ## Architectural Invariants
//! 1. **Album Existence Invariant:** An `Album` exists in `albums` if and only if
//!    at least one indexed `Track` references it. If count drops to zero, the album
//!    and its secondary references are immediately purged.
//! 2. **Artist Existence Invariant:** An `Artist` exists in `artists` if and only if
//!    it has at least one valid track or album association. If references drop to
//!    zero, the artist is immediately pruned.
//! 3. **Bidirectional Referential Consistency:** Every entity association in primary
//!    tables is mirrored in secondary lookup indexes, and vice versa.
//! 4. **Non-Empty Discovery Origins Invariant:** Every `Track` has at least one active
//!    `DiscoveryOrigin`, and `track.source` routes to an active origin.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::fmt;
use std::path::{Path, PathBuf};

use crate::domain::album::Album;
use crate::domain::artist::Artist;
use crate::domain::errors::ValidationError;
use crate::domain::identifiers::{AlbumId, ArtistId, TrackId};
use crate::domain::track::{Track, TrackSource};
use crate::library::discovery::{normalize_path, DiscoveryResult};
use crate::library::metadata::ExtractedFileMetadata;

/// Provenance ranking of an extracted metadata property.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MetadataProvenance {
    /// Partial or unverified tag extracted during sparse probing.
    Partial = 0,
    /// Fallback tag synthesized from track artist or directory name.
    Fallback = 1,
    /// Authoritative tag explicitly present in the scanned audio container.
    Authoritative = 2,
}

impl fmt::Display for MetadataProvenance {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Partial => write!(f, "Partial"),
            Self::Fallback => write!(f, "Fallback"),
            Self::Authoritative => write!(f, "Authoritative"),
        }
    }
}

/// A metadata property bundled with its extraction provenance.
///
/// Distinguishes authoritative presence/removal from fallback synthesis
/// and unavailable tags.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProvenancedField<T> {
    /// The container tag authoritatively contained this value.
    Authoritative(T),
    /// The value was synthesized via fallback logic (e.g. track artist used for album).
    Fallback(T),
    /// The value was extracted via partial or unverified probing.
    Partial(T),
    /// The tag was not present or unavailable in the scanned container.
    Unavailable,
}

impl<T> ProvenancedField<T> {
    /// Constructs an authoritative field.
    pub const fn authoritative(val: T) -> Self {
        Self::Authoritative(val)
    }

    /// Constructs a fallback field.
    pub const fn fallback(val: T) -> Self {
        Self::Fallback(val)
    }

    /// Constructs a partial field.
    pub const fn partial(val: T) -> Self {
        Self::Partial(val)
    }

    /// Returns the associated [`MetadataProvenance`], or `None` if `Unavailable`.
    #[must_use]
    pub fn provenance(&self) -> Option<MetadataProvenance> {
        match self {
            Self::Authoritative(_) => Some(MetadataProvenance::Authoritative),
            Self::Fallback(_) => Some(MetadataProvenance::Fallback),
            Self::Partial(_) => Some(MetadataProvenance::Partial),
            Self::Unavailable => None,
        }
    }

    /// Returns a reference to the contained value, if present.
    #[must_use]
    pub fn value(&self) -> Option<&T> {
        match self {
            Self::Authoritative(v) | Self::Fallback(v) | Self::Partial(v) => Some(v),
            Self::Unavailable => None,
        }
    }

    /// Consumes the field and returns the contained value, if present.
    #[must_use]
    pub fn into_value(self) -> Option<T> {
        match self {
            Self::Authoritative(v) | Self::Fallback(v) | Self::Partial(v) => Some(v),
            Self::Unavailable => None,
        }
    }

    /// Returns `true` if the field is `Unavailable`.
    #[must_use]
    pub const fn is_unavailable(&self) -> bool {
        matches!(self, Self::Unavailable)
    }

    /// Evaluates whether this field can replace an existing provenance level.
    ///
    /// Rules:
    /// - `Unavailable` NEVER replaces existing data.
    /// - If there is no existing provenance (`None`), any incoming value replaces.
    /// - If there is existing provenance, incoming provenance must be >= existing provenance.
    #[must_use]
    pub fn can_replace(&self, existing_provenance: Option<MetadataProvenance>) -> bool {
        match (self.provenance(), existing_provenance) {
            (None, _) => false,
            (Some(_), None) => true,
            (Some(incoming), Some(existing)) => incoming >= existing,
        }
    }
}

/// Path-level record of a specific discovery encounter for a canonical track.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct DiscoveryOrigin {
    /// Normalized directory root that initiated this discovery scan.
    pub discovery_root: String,
    /// Exact normalized path where the entry was encountered (may be a symlink).
    pub discovery_path: String,
    /// Filesystem path to use when opening the file for audio playback.
    pub source_path: PathBuf,
}

impl DiscoveryOrigin {
    /// Constructs a new [`DiscoveryOrigin`] with normalized root and discovery paths.
    pub fn new(discovery_root: &Path, discovery_path: &Path, source_path: PathBuf) -> Self {
        Self {
            discovery_root: normalize_path(discovery_root),
            discovery_path: normalize_path(discovery_path),
            source_path,
        }
    }
}

/// Classification of errors originating from index mutations or invariant checks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LibraryIndexError {
    /// Requested track was not found in the index.
    TrackNotFound(TrackId),
    /// Requested album was not found in the index.
    AlbumNotFound(AlbumId),
    /// Requested artist was not found in the index.
    ArtistNotFound(ArtistId),
    /// Origin not found for given track and path.
    OriginNotFound {
        /// Track identifier.
        track_id: TrackId,
        /// Path that was not found.
        path: String,
    },
    /// An entity validation error occurred.
    Validation(ValidationError),
    /// A core index invariant was violated.
    InvariantViolation(String),
}

impl fmt::Display for LibraryIndexError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TrackNotFound(id) => write!(f, "Track not found: {id}"),
            Self::AlbumNotFound(id) => write!(f, "Album not found: {id}"),
            Self::ArtistNotFound(id) => write!(f, "Artist not found: {id}"),
            Self::OriginNotFound { track_id, path } => {
                write!(f, "Origin '{path}' not found for track {track_id}")
            }
            Self::Validation(err) => write!(f, "Validation error: {err}"),
            Self::InvariantViolation(msg) => write!(f, "Index invariant violation: {msg}"),
        }
    }
}

impl std::error::Error for LibraryIndexError {}

impl From<ValidationError> for LibraryIndexError {
    fn from(err: ValidationError) -> Self {
        Self::Validation(err)
    }
}

/// Result of an individual track upsert operation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UpsertTrackResult {
    /// A new canonical track entity was inserted into the index.
    Inserted,
    /// An existing canonical track's metadata was updated.
    Updated,
    /// An existing track received an additional discovery origin.
    OriginAdded,
}

/// Detailed metrics report summarizing changes applied during transactional reconciliation.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ReconciliationReport {
    /// Total tracks added.
    pub tracks_added: usize,
    /// Total tracks updated.
    pub tracks_updated: usize,
    /// Total tracks removed.
    pub tracks_removed: usize,
    /// Total origins added.
    pub origins_added: usize,
    /// Total origins removed.
    pub origins_removed: usize,
    /// Total albums added.
    pub albums_added: usize,
    /// Total albums removed.
    pub albums_removed: usize,
    /// Total artists added.
    pub artists_added: usize,
    /// Total artists removed.
    pub artists_removed: usize,
    /// Total origins retained due to inaccessible subtrees or scan issues.
    pub protected_origins_retained: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
struct TrackFieldProvenance {
    artists: Option<MetadataProvenance>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
struct AlbumFieldProvenance {
    artists: Option<MetadataProvenance>,
    release_year: Option<MetadataProvenance>,
    artwork_uri: Option<MetadataProvenance>,
}

/// Canonical in-memory index for music entities and relationships.
#[derive(Debug, Clone, Default)]
pub struct LibraryIndex {
    /// Primary track storage keyed by canonical TrackId.
    tracks: HashMap<TrackId, Track>,
    /// Primary artist storage keyed by canonical ArtistId.
    artists: HashMap<ArtistId, Artist>,
    /// Primary album storage keyed by derived AlbumId.
    albums: HashMap<AlbumId, Album>,
    /// Secondary Index: ArtistId -> sorted set of TrackIds performing on the track.
    track_artists: HashMap<ArtistId, BTreeSet<TrackId>>,
    /// Secondary Index: ArtistId -> sorted set of AlbumIds credited as album artist.
    album_artists: HashMap<ArtistId, BTreeSet<AlbumId>>,
    /// Secondary Index: AlbumId -> sorted set of TrackIds contained in the album.
    album_tracks: HashMap<AlbumId, BTreeSet<TrackId>>,
    /// Canonical TrackId -> Set of distinct DiscoveryOrigins.
    track_origins: HashMap<TrackId, HashSet<DiscoveryOrigin>>,
    /// Field-level provenance tracking for tracks.
    track_provenance: HashMap<TrackId, TrackFieldProvenance>,
    /// Field-level provenance tracking for albums.
    album_provenance: HashMap<AlbumId, AlbumFieldProvenance>,
}

impl LibraryIndex {
    /// Constructs an empty [`LibraryIndex`].
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Number of indexed tracks.
    #[must_use]
    pub fn track_count(&self) -> usize {
        self.tracks.len()
    }

    /// Number of indexed artists.
    #[must_use]
    pub fn artist_count(&self) -> usize {
        self.artists.len()
    }

    /// Number of indexed albums.
    #[must_use]
    pub fn album_count(&self) -> usize {
        self.albums.len()
    }

    /// Returns `true` if the index contains no tracks.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.tracks.is_empty()
    }

    /// Retrieves a track reference by its canonical [`TrackId`].
    #[must_use]
    pub fn track(&self, id: &TrackId) -> Option<&Track> {
        self.tracks.get(id)
    }

    /// Retrieves an artist reference by its [`ArtistId`].
    #[must_use]
    pub fn artist(&self, id: &ArtistId) -> Option<&Artist> {
        self.artists.get(id)
    }

    /// Retrieves an album reference by its [`AlbumId`].
    #[must_use]
    pub fn album(&self, id: &AlbumId) -> Option<&Album> {
        self.albums.get(id)
    }

    /// Returns the active discovery origins registered for a track.
    #[must_use]
    pub fn origins_for_track(&self, id: &TrackId) -> Option<&HashSet<DiscoveryOrigin>> {
        self.track_origins.get(id)
    }

    /// Returns all tracks sorted deterministically by title (case-insensitive) then [`TrackId`].
    #[must_use]
    pub fn tracks(&self) -> Vec<&Track> {
        let mut list: Vec<&Track> = self.tracks.values().collect();
        list.sort_by(|a, b| {
            let a_title = a.title.to_lowercase();
            let b_title = b.title.to_lowercase();
            match a_title.cmp(&b_title) {
                std::cmp::Ordering::Equal => a.id.cmp(&b.id),
                ord => ord,
            }
        });
        list
    }

    /// Returns all artists sorted deterministically by name (case-insensitive) then [`ArtistId`].
    #[must_use]
    pub fn artists(&self) -> Vec<&Artist> {
        let mut list: Vec<&Artist> = self.artists.values().collect();
        list.sort_by(|a, b| {
            let a_name = a.name.to_lowercase();
            let b_name = b.name.to_lowercase();
            match a_name.cmp(&b_name) {
                std::cmp::Ordering::Equal => a.id.cmp(&b.id),
                ord => ord,
            }
        });
        list
    }

    /// Returns all albums sorted deterministically by title (case-insensitive) then [`AlbumId`].
    #[must_use]
    pub fn albums(&self) -> Vec<&Album> {
        let mut list: Vec<&Album> = self.albums.values().collect();
        list.sort_by(|a, b| {
            let a_title = a.title.to_lowercase();
            let b_title = b.title.to_lowercase();
            match a_title.cmp(&b_title) {
                std::cmp::Ordering::Equal => a.id.cmp(&b.id),
                ord => ord,
            }
        });
        list
    }

    /// Returns tracks by a performing artist, sorted deterministically by title then [`TrackId`].
    #[must_use]
    pub fn tracks_by_artist(&self, artist_id: &ArtistId) -> Vec<&Track> {
        let Some(track_ids) = self.track_artists.get(artist_id) else {
            return Vec::new();
        };
        let mut list: Vec<&Track> = track_ids
            .iter()
            .filter_map(|id| self.tracks.get(id))
            .collect();
        list.sort_by(|a, b| {
            let a_title = a.title.to_lowercase();
            let b_title = b.title.to_lowercase();
            match a_title.cmp(&b_title) {
                std::cmp::Ordering::Equal => a.id.cmp(&b.id),
                ord => ord,
            }
        });
        list
    }

    /// Returns tracks in an album, sorted by disc number, track number, then [`TrackId`].
    #[must_use]
    pub fn tracks_by_album(&self, album_id: &AlbumId) -> Vec<&Track> {
        let Some(track_ids) = self.album_tracks.get(album_id) else {
            return Vec::new();
        };
        let mut list: Vec<&Track> = track_ids
            .iter()
            .filter_map(|id| self.tracks.get(id))
            .collect();
        list.sort_by(|a, b| {
            let a_disc = a.disc_number.unwrap_or(1);
            let b_disc = b.disc_number.unwrap_or(1);
            match a_disc.cmp(&b_disc) {
                std::cmp::Ordering::Equal => {
                    let a_num = a.track_number.unwrap_or(u32::MAX);
                    let b_num = b.track_number.unwrap_or(u32::MAX);
                    match a_num.cmp(&b_num) {
                        std::cmp::Ordering::Equal => a.id.cmp(&b.id),
                        ord => ord,
                    }
                }
                ord => ord,
            }
        });
        list
    }

    /// Returns albums by credited artist, sorted by release year descending, title, then [`AlbumId`].
    #[must_use]
    pub fn albums_by_artist(&self, artist_id: &ArtistId) -> Vec<&Album> {
        let Some(album_ids) = self.album_artists.get(artist_id) else {
            return Vec::new();
        };
        let mut list: Vec<&Album> = album_ids
            .iter()
            .filter_map(|id| self.albums.get(id))
            .collect();
        list.sort_by(|a, b| match (a.release_year, b.release_year) {
            (Some(ay), Some(by)) => match by.cmp(&ay) {
                std::cmp::Ordering::Equal => {
                    let a_title = a.title.to_lowercase();
                    let b_title = b.title.to_lowercase();
                    match a_title.cmp(&b_title) {
                        std::cmp::Ordering::Equal => a.id.cmp(&b.id),
                        ord => ord,
                    }
                }
                ord => ord,
            },
            (Some(_), None) => std::cmp::Ordering::Less,
            (None, Some(_)) => std::cmp::Ordering::Greater,
            (None, None) => {
                let a_title = a.title.to_lowercase();
                let b_title = b.title.to_lowercase();
                match a_title.cmp(&b_title) {
                    std::cmp::Ordering::Equal => a.id.cmp(&b.id),
                    ord => ord,
                }
            }
        });
        list
    }

    /// Substring search over track titles, credited artist names, and album titles.
    ///
    /// Query string is trimmed. If empty, returns an empty vector.
    /// Sorting is deterministic: primary by lowercase title, tie-broken by [`TrackId`].
    #[must_use]
    pub fn search(&self, query: &str) -> Vec<&Track> {
        let q = query.trim().to_lowercase();
        if q.is_empty() {
            return Vec::new();
        }

        let mut matches: Vec<&Track> = self
            .tracks
            .values()
            .filter(|track| {
                if track.title.to_lowercase().contains(&q) {
                    return true;
                }
                for art_id in &track.artists {
                    if let Some(artist) = self.artists.get(art_id) {
                        if artist.name.to_lowercase().contains(&q) {
                            return true;
                        }
                    }
                }
                if let Some(album_id) = &track.album {
                    if let Some(album) = self.albums.get(album_id) {
                        if album.title.to_lowercase().contains(&q) {
                            return true;
                        }
                    }
                }
                false
            })
            .collect();

        matches.sort_by(|a, b| {
            let a_title = a.title.to_lowercase();
            let b_title = b.title.to_lowercase();
            match a_title.cmp(&b_title) {
                std::cmp::Ordering::Equal => a.id.cmp(&b.id),
                ord => ord,
            }
        });
        matches
    }

    /// Inserts or updates a track, its origin, and its associated album and artists.
    ///
    /// Preflight validates entities and maintains bidirectional consistency.
    pub fn upsert_track(
        &mut self,
        track: Track,
        origin: DiscoveryOrigin,
        album: Option<Album>,
        track_artists: Vec<Artist>,
        album_artists: Vec<Artist>,
    ) -> Result<UpsertTrackResult, LibraryIndexError> {
        let track_id = track.id.clone();

        // 1. Ensure artists exist in self.artists
        for art in track_artists {
            self.artists.entry(art.id.clone()).or_insert(art);
        }
        for art in album_artists {
            self.artists.entry(art.id.clone()).or_insert(art);
        }

        // 2. Ensure album exists and update album secondary indices
        if let Some(alb) = album {
            let alb_id = alb.id.clone();
            let entry = self.albums.entry(alb_id.clone()).or_insert(alb);
            for art_id in &entry.artists {
                self.album_artists
                    .entry(art_id.clone())
                    .or_default()
                    .insert(alb_id.clone());
            }
        }

        // 3. Check if track already exists
        if self.tracks.contains_key(&track_id) {
            let origins = self.track_origins.entry(track_id.clone()).or_default();
            let is_new_origin = origins.insert(origin);

            let mut artists_to_prune = Vec::new();
            let mut album_to_prune = None;

            {
                let existing_track = self.tracks.get_mut(&track_id).unwrap();

                // Reconcile track performing artists if updated
                if existing_track.artists != track.artists {
                    for old_art in &existing_track.artists {
                        if !track.artists.contains(old_art) {
                            artists_to_prune.push(old_art.clone());
                        }
                    }
                    existing_track.artists = track.artists.clone();
                }

                // Reconcile album association if changed
                if existing_track.album != track.album {
                    if let Some(old_alb) = &existing_track.album {
                        album_to_prune = Some(old_alb.clone());
                    }
                    existing_track.album = track.album.clone();
                }

                // Update scalar fields non-destructively
                if track.duration.is_some() {
                    existing_track.duration = track.duration;
                }
                if track.track_number.is_some() {
                    existing_track.track_number = track.track_number;
                }
                if track.disc_number.is_some() {
                    existing_track.disc_number = track.disc_number;
                }
                existing_track.title = track.title;
            }

            // Update secondary index for artists
            for old_art in &artists_to_prune {
                if let Some(set) = self.track_artists.get_mut(old_art) {
                    set.remove(&track_id);
                    if set.is_empty() {
                        self.track_artists.remove(old_art);
                    }
                }
                self.prune_artist_if_unreferenced(old_art);
            }
            for new_art in &track.artists {
                self.track_artists
                    .entry(new_art.clone())
                    .or_default()
                    .insert(track_id.clone());
            }

            // Update secondary index for album
            if let Some(old_alb) = album_to_prune {
                if let Some(set) = self.album_tracks.get_mut(&old_alb) {
                    set.remove(&track_id);
                }
                self.prune_album_if_empty(&old_alb);
            }
            if let Some(new_alb) = &track.album {
                self.album_tracks
                    .entry(new_alb.clone())
                    .or_default()
                    .insert(track_id.clone());
            }

            if is_new_origin {
                Ok(UpsertTrackResult::OriginAdded)
            } else {
                Ok(UpsertTrackResult::Updated)
            }
        } else {
            // New track insertion
            for art_id in &track.artists {
                self.track_artists
                    .entry(art_id.clone())
                    .or_default()
                    .insert(track_id.clone());
            }

            if let Some(alb_id) = &track.album {
                self.album_tracks
                    .entry(alb_id.clone())
                    .or_default()
                    .insert(track_id.clone());
            }

            let mut origins = HashSet::new();
            origins.insert(origin);
            self.track_origins.insert(track_id.clone(), origins);
            self.tracks.insert(track_id, track);

            Ok(UpsertTrackResult::Inserted)
        }
    }

    /// Authoritatively updates the performing artists of a track, respecting provenance.
    pub fn update_track_artists(
        &mut self,
        track_id: &TrackId,
        field: ProvenancedField<Vec<Artist>>,
    ) -> Result<bool, LibraryIndexError> {
        let existing_prov = self.track_provenance.get(track_id).and_then(|p| p.artists);

        if !field.can_replace(existing_prov) {
            return Ok(false);
        }

        let new_prov = field.provenance();
        let Some(new_artists) = field.into_value() else {
            return Ok(false);
        };

        if !self.tracks.contains_key(track_id) {
            return Err(LibraryIndexError::TrackNotFound(track_id.clone()));
        }

        let new_art_ids: Vec<ArtistId> = new_artists.iter().map(|a| a.id.clone()).collect();

        // 1. Add new artists to self.artists
        for art in new_artists {
            self.artists.entry(art.id.clone()).or_insert(art);
        }

        // 2. Identify artists to prune and update track entity
        let mut artists_to_prune = Vec::new();
        {
            let track = self.tracks.get_mut(track_id).unwrap();
            for old_art in &track.artists {
                if !new_art_ids.contains(old_art) {
                    artists_to_prune.push(old_art.clone());
                }
            }
            track.artists = new_art_ids.clone();
        }

        // 3. Update secondary index and prune unreferenced
        for old_art in artists_to_prune {
            if let Some(set) = self.track_artists.get_mut(&old_art) {
                set.remove(track_id);
                if set.is_empty() {
                    self.track_artists.remove(&old_art);
                }
            }
            self.prune_artist_if_unreferenced(&old_art);
        }

        for new_id in new_art_ids {
            self.track_artists
                .entry(new_id)
                .or_default()
                .insert(track_id.clone());
        }

        self.track_provenance
            .entry(track_id.clone())
            .or_default()
            .artists = new_prov;

        Ok(true)
    }

    /// Authoritatively updates the artists credited on an album, respecting provenance.
    pub fn update_album_artists(
        &mut self,
        album_id: &AlbumId,
        field: ProvenancedField<Vec<Artist>>,
    ) -> Result<bool, LibraryIndexError> {
        let existing_prov = self.album_provenance.get(album_id).and_then(|p| p.artists);

        if !field.can_replace(existing_prov) {
            return Ok(false);
        }

        let new_prov = field.provenance();
        let Some(new_artists) = field.into_value() else {
            return Ok(false);
        };

        if !self.albums.contains_key(album_id) {
            return Err(LibraryIndexError::AlbumNotFound(album_id.clone()));
        }

        let new_art_ids: Vec<ArtistId> = new_artists.iter().map(|a| a.id.clone()).collect();

        // 1. Add new artists to self.artists
        for art in new_artists {
            self.artists.entry(art.id.clone()).or_insert(art);
        }

        // 2. Identify artists to prune and update album entity
        let mut artists_to_prune = Vec::new();
        {
            let album = self.albums.get_mut(album_id).unwrap();
            for old_art in &album.artists {
                if !new_art_ids.contains(old_art) {
                    artists_to_prune.push(old_art.clone());
                }
            }
            album.artists = new_art_ids.clone();
        }

        // 3. Update secondary index and prune unreferenced
        for old_art in artists_to_prune {
            if let Some(set) = self.album_artists.get_mut(&old_art) {
                set.remove(album_id);
                if set.is_empty() {
                    self.album_artists.remove(&old_art);
                }
            }
            self.prune_artist_if_unreferenced(&old_art);
        }

        for new_id in new_art_ids {
            self.album_artists
                .entry(new_id)
                .or_default()
                .insert(album_id.clone());
        }

        self.album_provenance
            .entry(album_id.clone())
            .or_default()
            .artists = new_prov;

        Ok(true)
    }

    /// Authoritatively updates or clears the release year on an album, respecting provenance.
    pub fn update_album_release_year(
        &mut self,
        album_id: &AlbumId,
        field: ProvenancedField<Option<u32>>,
    ) -> Result<bool, LibraryIndexError> {
        let existing_prov = self
            .album_provenance
            .get(album_id)
            .and_then(|p| p.release_year);

        if !field.can_replace(existing_prov) {
            return Ok(false);
        }

        let new_prov = field.provenance();
        let Some(year_opt) = field.into_value() else {
            return Ok(false);
        };

        let Some(album) = self.albums.get_mut(album_id) else {
            return Err(LibraryIndexError::AlbumNotFound(album_id.clone()));
        };

        album.release_year = year_opt;
        self.album_provenance
            .entry(album_id.clone())
            .or_default()
            .release_year = new_prov;

        Ok(true)
    }

    /// Authoritatively updates or clears the artwork URI on an album, respecting provenance.
    pub fn update_album_artwork_uri(
        &mut self,
        album_id: &AlbumId,
        field: ProvenancedField<Option<String>>,
    ) -> Result<bool, LibraryIndexError> {
        let existing_prov = self
            .album_provenance
            .get(album_id)
            .and_then(|p| p.artwork_uri);

        if !field.can_replace(existing_prov) {
            return Ok(false);
        }

        let new_prov = field.provenance();
        let Some(uri_opt) = field.into_value() else {
            return Ok(false);
        };

        let Some(album) = self.albums.get_mut(album_id) else {
            return Err(LibraryIndexError::AlbumNotFound(album_id.clone()));
        };

        album.artwork_uri = uri_opt;
        self.album_provenance
            .entry(album_id.clone())
            .or_default()
            .artwork_uri = new_prov;

        Ok(true)
    }

    /// Removes a specific discovery origin from a track.
    ///
    /// If other origins survive:
    /// - If the track's current source path belonged to the removed origin,
    ///   its source path is deterministically fallen back to a surviving origin.
    ///
    /// If no origins survive:
    /// - Cascadingly purges the track, unreferenced albums, and unreferenced artists.
    pub fn remove_origin(
        &mut self,
        track_id: &TrackId,
        discovery_path: &str,
    ) -> Result<bool, LibraryIndexError> {
        let Some(origins) = self.track_origins.get_mut(track_id) else {
            return Err(LibraryIndexError::TrackNotFound(track_id.clone()));
        };

        let initial_count = origins.len();
        origins.retain(|o| o.discovery_path != discovery_path);

        if origins.len() == initial_count {
            return Ok(false);
        }

        if origins.is_empty() {
            self.track_origins.remove(track_id);
            self.remove_track(track_id)?;
        } else {
            // Check if track.source needs fallback update
            let fallback_origin = {
                let mut sorted: Vec<&DiscoveryOrigin> = origins.iter().collect();
                sorted.sort_by(|a, b| a.discovery_path.cmp(&b.discovery_path));
                sorted.first().copied().cloned()
            };

            if let Some(track) = self.tracks.get_mut(track_id) {
                let current_uri = track.source.uri();
                if current_uri == discovery_path {
                    if let Some(fo) = fallback_origin {
                        track.source = TrackSource::LocalFile {
                            path: fo.source_path.to_string_lossy().to_string(),
                        };
                    }
                }
            }
        }

        Ok(true)
    }

    /// Removes a track from the index, cascading to albums and artists if unreferenced.
    pub fn remove_track(&mut self, track_id: &TrackId) -> Result<bool, LibraryIndexError> {
        let Some(track) = self.tracks.remove(track_id) else {
            return Ok(false);
        };

        // Remove origins
        self.track_origins.remove(track_id);
        self.track_provenance.remove(track_id);

        // Remove track from performing artists
        for art_id in &track.artists {
            if let Some(set) = self.track_artists.get_mut(art_id) {
                set.remove(track_id);
                if set.is_empty() {
                    self.track_artists.remove(art_id);
                }
            }
            self.prune_artist_if_unreferenced(art_id);
        }

        // Remove track from album
        if let Some(alb_id) = &track.album {
            if let Some(set) = self.album_tracks.get_mut(alb_id) {
                set.remove(track_id);
            }
            self.prune_album_if_empty(alb_id);
        }

        Ok(true)
    }

    /// Prunes an album if its track reference set is empty.
    fn prune_album_if_empty(&mut self, album_id: &AlbumId) {
        let is_empty = self
            .album_tracks
            .get(album_id)
            .is_none_or(|set| set.is_empty());

        if is_empty {
            self.album_tracks.remove(album_id);
            self.album_provenance.remove(album_id);
            if let Some(album) = self.albums.remove(album_id) {
                for art_id in &album.artists {
                    if let Some(set) = self.album_artists.get_mut(art_id) {
                        set.remove(album_id);
                        if set.is_empty() {
                            self.album_artists.remove(art_id);
                        }
                    }
                    self.prune_artist_if_unreferenced(art_id);
                }
            }
        }
    }

    /// Prunes an artist if both track and album references are zero.
    fn prune_artist_if_unreferenced(&mut self, artist_id: &ArtistId) {
        let track_refs = self.track_artists.get(artist_id).map_or(0, |s| s.len());
        let album_refs = self.album_artists.get(artist_id).map_or(0, |s| s.len());

        if track_refs == 0 && album_refs == 0 {
            self.track_artists.remove(artist_id);
            self.album_artists.remove(artist_id);
            self.artists.remove(artist_id);
        }
    }

    /// Verifies all four core index invariants across the entire index.
    ///
    /// # Errors
    /// Returns [`LibraryIndexError::InvariantViolation`] detailing the failure if any invariant is broken.
    pub fn verify_invariants(&self) -> Result<(), LibraryIndexError> {
        // Invariant 1: Album Existence Invariant
        // Every album in self.albums has at least 1 track in self.album_tracks
        for album_id in self.albums.keys() {
            let count = self.album_tracks.get(album_id).map_or(0, |s| s.len());
            if count == 0 {
                return Err(LibraryIndexError::InvariantViolation(format!(
                    "Invariant 1 violated: Album {} has 0 tracks in album_tracks",
                    album_id.as_str()
                )));
            }
        }
        for (album_id, tracks) in &self.album_tracks {
            if !self.albums.contains_key(album_id) {
                return Err(LibraryIndexError::InvariantViolation(format!(
                    "Invariant 1 violated: album_tracks contains unindexed album {}",
                    album_id.as_str()
                )));
            }
            if tracks.is_empty() {
                return Err(LibraryIndexError::InvariantViolation(format!(
                    "Invariant 1 violated: album_tracks contains empty set for {}",
                    album_id.as_str()
                )));
            }
        }

        // Invariant 2: Artist Existence Invariant
        // Every artist in self.artists has at least 1 track or album reference
        for artist_id in self.artists.keys() {
            let track_count = self.track_artists.get(artist_id).map_or(0, |s| s.len());
            let album_count = self.album_artists.get(artist_id).map_or(0, |s| s.len());
            if track_count + album_count == 0 {
                return Err(LibraryIndexError::InvariantViolation(format!(
                    "Invariant 2 violated: Artist {} has 0 track or album references",
                    artist_id.as_str()
                )));
            }
        }
        for (artist_id, tracks) in &self.track_artists {
            if !self.artists.contains_key(artist_id) {
                return Err(LibraryIndexError::InvariantViolation(format!(
                    "Invariant 2 violated: track_artists contains unindexed artist {}",
                    artist_id.as_str()
                )));
            }
            if tracks.is_empty() {
                return Err(LibraryIndexError::InvariantViolation(format!(
                    "Invariant 2 violated: track_artists has empty set for {}",
                    artist_id.as_str()
                )));
            }
        }
        for (artist_id, albums) in &self.album_artists {
            if !self.artists.contains_key(artist_id) {
                return Err(LibraryIndexError::InvariantViolation(format!(
                    "Invariant 2 violated: album_artists contains unindexed artist {}",
                    artist_id.as_str()
                )));
            }
            if albums.is_empty() {
                return Err(LibraryIndexError::InvariantViolation(format!(
                    "Invariant 2 violated: album_artists has empty set for {}",
                    artist_id.as_str()
                )));
            }
        }

        // Invariant 3: Bidirectional Referential Consistency
        for (track_id, track) in &self.tracks {
            for art_id in &track.artists {
                if !self.artists.contains_key(art_id) {
                    return Err(LibraryIndexError::InvariantViolation(format!(
                        "Invariant 3 violated: Track {} references unindexed artist {}",
                        track_id.as_str(),
                        art_id.as_str()
                    )));
                }
                if !self
                    .track_artists
                    .get(art_id)
                    .is_some_and(|s| s.contains(track_id))
                {
                    return Err(LibraryIndexError::InvariantViolation(format!(
                        "Invariant 3 violated: Track {} not indexed in track_artists for {}",
                        track_id.as_str(),
                        art_id.as_str()
                    )));
                }
            }
            if let Some(alb_id) = &track.album {
                if !self.albums.contains_key(alb_id) {
                    return Err(LibraryIndexError::InvariantViolation(format!(
                        "Invariant 3 violated: Track {} references unindexed album {}",
                        track_id.as_str(),
                        alb_id.as_str()
                    )));
                }
                if !self
                    .album_tracks
                    .get(alb_id)
                    .is_some_and(|s| s.contains(track_id))
                {
                    return Err(LibraryIndexError::InvariantViolation(format!(
                        "Invariant 3 violated: Track {} not indexed in album_tracks for {}",
                        track_id.as_str(),
                        alb_id.as_str()
                    )));
                }
            }
        }
        for (alb_id, album) in &self.albums {
            for art_id in &album.artists {
                if !self.artists.contains_key(art_id) {
                    return Err(LibraryIndexError::InvariantViolation(format!(
                        "Invariant 3 violated: Album {} references unindexed artist {}",
                        alb_id.as_str(),
                        art_id.as_str()
                    )));
                }
                if !self
                    .album_artists
                    .get(art_id)
                    .is_some_and(|s| s.contains(alb_id))
                {
                    return Err(LibraryIndexError::InvariantViolation(format!(
                        "Invariant 3 violated: Album {} not indexed in album_artists for {}",
                        alb_id.as_str(),
                        art_id.as_str()
                    )));
                }
            }
        }

        // Invariant 4: Non-Empty Discovery Origins Invariant
        for (track_id, track) in &self.tracks {
            let origins = self.track_origins.get(track_id);
            match origins {
                Some(set) if !set.is_empty() => {
                    let track_source_uri = track.source.uri();
                    let matches_origin = set.iter().any(|o| {
                        o.source_path.to_string_lossy() == track_source_uri
                            || o.discovery_path == track_source_uri
                    });
                    if !matches_origin {
                        return Err(LibraryIndexError::InvariantViolation(format!(
                            "Invariant 4 violated: Track {} source '{}' does not match any active origin",
                            track_id.as_str(),
                            track_source_uri
                        )));
                    }
                }
                _ => {
                    return Err(LibraryIndexError::InvariantViolation(format!(
                        "Invariant 4 violated: Track {} has zero discovery origins",
                        track_id.as_str()
                    )));
                }
            }
        }
        for (track_id, origins) in &self.track_origins {
            if !self.tracks.contains_key(track_id) {
                return Err(LibraryIndexError::InvariantViolation(format!(
                    "Invariant 4 violated: track_origins contains unindexed track {}",
                    track_id.as_str()
                )));
            }
            if origins.is_empty() {
                return Err(LibraryIndexError::InvariantViolation(format!(
                    "Invariant 4 violated: track_origins contains empty set for {}",
                    track_id.as_str()
                )));
            }
        }

        Ok(())
    }

    /// Transactionally reconciles the index against a discovery scan and extracted metadata.
    ///
    /// Follows the staged reconciliation strategy:
    /// 1. Identifies protected paths (inaccessible subtrees, discovery issues, extraction failures).
    /// 2. Clones the index into a `staged` state.
    /// 3. Applies incoming extractions and origin additions to `staged`.
    /// 4. Removes non-observed, non-protected origins from `staged`.
    /// 5. Validates all index invariants on `staged`.
    /// 6. Atomic state replacement via [`std::mem::swap`].
    ///
    /// Any failure leaves the active index completely untouched.
    pub fn reconcile(
        &mut self,
        discovery: &DiscoveryResult,
        extracted_items: Vec<ExtractedFileMetadata>,
        extraction_failures: &[String],
    ) -> Result<ReconciliationReport, LibraryIndexError> {
        // 1. Build protected paths set and helper
        let root_str = discovery.normalized_root.as_str();
        let issues: HashSet<String> = discovery.issues.iter().map(|i| i.path.clone()).collect();
        let failures: HashSet<String> = extraction_failures.iter().cloned().collect();

        // 2. Clone active index into staged workspace
        let mut staged = self.clone();

        let initial_track_count = self.track_count();
        let initial_album_count = self.album_count();
        let initial_artist_count = self.artist_count();
        let mut tracks_added = 0;
        let mut tracks_updated = 0;
        let mut origins_added = 0;

        // Collect newly discovered paths
        let mut observed_discovery_paths: HashSet<String> = HashSet::new();

        // 3. Apply incoming extractions to staged
        for extracted in extracted_items {
            let track = Track::from_extracted(&extracted)?;
            let album = Album::from_extracted(&extracted)?;
            let track_artist = Artist::from_extracted_track_artist(&extracted)?;
            let album_artist = Artist::from_extracted_album_artist(&extracted)?;

            let mut track_artists = Vec::new();
            if let Some(art) = track_artist {
                track_artists.push(art);
            }

            let mut album_artists = Vec::new();
            if let Some(art) = album_artist {
                album_artists.push(art);
            }

            let disc_path = normalize_path(&extracted.discovered.original_path);
            observed_discovery_paths.insert(disc_path.clone());

            let origin = DiscoveryOrigin {
                discovery_root: root_str.to_string(),
                discovery_path: disc_path,
                source_path: extracted.discovered.original_path.clone(),
            };

            let res = staged.upsert_track(track, origin, album, track_artists, album_artists)?;

            match res {
                UpsertTrackResult::Inserted => tracks_added += 1,
                UpsertTrackResult::Updated => tracks_updated += 1,
                UpsertTrackResult::OriginAdded => origins_added += 1,
            }
        }

        // 4. Determine origins to remove vs retain
        let mut origins_to_remove: Vec<(TrackId, String)> = Vec::new();
        let mut protected_origins_retained = 0;

        for (track_id, origins) in &staged.track_origins {
            for origin in origins {
                if origin.discovery_root != root_str {
                    // Different scan root, outside scope of this reconciliation
                    continue;
                }

                if observed_discovery_paths.contains(&origin.discovery_path) {
                    // Encountered in current scan
                    continue;
                }

                // Check protection rules
                let is_under_inaccessible = discovery
                    .inaccessible_directories
                    .iter()
                    .any(|inacc| is_path_component_prefix(inacc, &origin.discovery_path));

                let has_issue = issues.contains(&origin.discovery_path);
                let failed_extraction = failures.contains(&origin.discovery_path)
                    || failures.contains(&origin.source_path.to_string_lossy().to_string())
                    || failures.contains(track_id.as_str());

                if is_under_inaccessible || has_issue || failed_extraction {
                    protected_origins_retained += 1;
                } else {
                    origins_to_remove.push((track_id.clone(), origin.discovery_path.clone()));
                }
            }
        }

        let origins_removed = origins_to_remove.len();
        for (track_id, disc_path) in origins_to_remove {
            staged.remove_origin(&track_id, &disc_path)?;
        }

        // 5. Verify all invariants on staged index
        staged.verify_invariants()?;

        // 6. Compute metrics
        let tracks_removed = initial_track_count
            .saturating_add(tracks_added)
            .saturating_sub(staged.track_count());
        let albums_added = staged.album_count().saturating_sub(initial_album_count);
        let albums_removed = initial_album_count.saturating_sub(staged.album_count());
        let artists_added = staged.artist_count().saturating_sub(initial_artist_count);
        let artists_removed = initial_artist_count.saturating_sub(staged.artist_count());

        let report = ReconciliationReport {
            tracks_added,
            tracks_updated,
            tracks_removed,
            origins_added,
            origins_removed,
            albums_added,
            albums_removed,
            artists_added,
            artists_removed,
            protected_origins_retained,
        };

        // 7. Atomic state swap
        std::mem::swap(self, &mut staged);

        Ok(report)
    }
}

/// Helper evaluating whether `prefix` forms a component-wise path prefix of `target`.
fn is_path_component_prefix(prefix: &str, target: &str) -> bool {
    let p_path = Path::new(prefix);
    let t_path = Path::new(target);
    let mut p_comps = p_path.components();
    let mut t_comps = t_path.components();

    loop {
        match (p_comps.next(), t_comps.next()) {
            (None, _) => return true,
            (Some(pc), Some(tc)) => {
                if pc != tc {
                    return false;
                }
            }
            (Some(_), None) => return false,
        }
    }
}
