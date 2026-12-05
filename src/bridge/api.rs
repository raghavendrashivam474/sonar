//! # SONAR — Bridge Public API
//!
//! Application-facing entry points exposed to Flutter through FRB v2.
//! Designed in strict conformance with `APPLICATION-CONTRACT.md` and `BRIDGE-CONTRACT.md`.

use crate::bridge::dto::{
    LibraryAlbumDto, LibraryArtistDto, LibraryScanResultDto, LibrarySnapshotDto, LibraryTrackDto,
    PlaybackSnapshotDto, QueueSnapshotDto, VisualizerFrameDto,
};
use flutter_rust_bridge::frb;

/// Returns the operational SONAR engine and bridge version string.
#[frb(sync)]
pub fn bridge_version() -> String {
    format!("{} [Bridge: FRB v2.13.0]", crate::banner())
}

/// Initializes the SONAR audio engine and bridge coordinator.
/// Safe to call multiple times (idempotent).
#[frb(sync)]
pub fn bridge_init() -> Result<bool, String> {
    let _ = crate::bridge::service::BridgeService::get_or_init();
    Ok(true)
}

/// Loads a local audio file and returns its initial playback snapshot.
pub fn bridge_load_file(path: String) -> Result<PlaybackSnapshotDto, String> {
    let service = crate::bridge::service::BridgeService::get_or_init();
    service.load_file(&path)
}

/// Adds a local file to the active playback queue.
pub fn bridge_add_to_queue(path: String) -> Result<QueueSnapshotDto, String> {
    let service = crate::bridge::service::BridgeService::get_or_init();
    service.add_to_queue(&path)
}

/// Plays a specific entry from the queue by its unique ID.
pub fn bridge_play_queue_entry(entry_id: String) -> Result<PlaybackSnapshotDto, String> {
    let service = crate::bridge::service::BridgeService::get_or_init();
    service.play_queue_entry(&entry_id)
}

/// Advances to the next track in the queue (non-wrapping).
pub fn bridge_next_track() -> Result<PlaybackSnapshotDto, String> {
    let service = crate::bridge::service::BridgeService::get_or_init();
    service.next_track()
}

/// Retreats to the previous track in the queue (non-wrapping).
pub fn bridge_previous_track() -> Result<PlaybackSnapshotDto, String> {
    let service = crate::bridge::service::BridgeService::get_or_init();
    service.previous_track()
}

/// Removes a queue entry by ID.
pub fn bridge_remove_from_queue(entry_id: String) -> Result<QueueSnapshotDto, String> {
    let service = crate::bridge::service::BridgeService::get_or_init();
    service.remove_from_queue(&entry_id)
}

/// Clears all entries from the queue.
pub fn bridge_clear_queue() -> Result<QueueSnapshotDto, String> {
    let service = crate::bridge::service::BridgeService::get_or_init();
    service.clear_queue()
}

/// Starts or resumes audio playback.
pub fn bridge_play() -> Result<(), String> {
    let service = crate::bridge::service::BridgeService::get_or_init();
    service.execute(crate::playback::PlaybackCommand::Play)
}

/// Pauses active audio rendering.
pub fn bridge_pause() -> Result<(), String> {
    let service = crate::bridge::service::BridgeService::get_or_init();
    service.execute(crate::playback::PlaybackCommand::Pause)
}

/// Toggles between Play and Pause states.
pub fn bridge_toggle_play_pause() -> Result<(), String> {
    let service = crate::bridge::service::BridgeService::get_or_init();
    service.execute(crate::playback::PlaybackCommand::TogglePlayPause)
}

/// Stops playback and resets stream position.
pub fn bridge_stop() -> Result<(), String> {
    let service = crate::bridge::service::BridgeService::get_or_init();
    service.execute(crate::playback::PlaybackCommand::Stop)
}

/// Sets output volume multiplier (`0.0..=1.0`).
pub fn bridge_set_volume(volume: f32) -> Result<(), String> {
    let service = crate::bridge::service::BridgeService::get_or_init();
    service.execute(crate::playback::PlaybackCommand::SetVolume(
        volume.clamp(0.0, 1.0),
    ))
}

/// Toggles audio output mute state.
pub fn bridge_toggle_mute() -> Result<(), String> {
    let service = crate::bridge::service::BridgeService::get_or_init();
    service.execute(crate::playback::PlaybackCommand::ToggleMute)
}

/// Retrieves an instantaneous non-blocking snapshot of playback state.
#[frb(sync)]
pub fn bridge_get_snapshot() -> PlaybackSnapshotDto {
    let service = crate::bridge::service::BridgeService::get_or_init();
    service.get_snapshot()
}

/// Retrieves an instantaneous non-blocking snapshot of the playback queue.
#[frb(sync)]
pub fn bridge_get_queue_snapshot() -> QueueSnapshotDto {
    let service = crate::bridge::service::BridgeService::get_or_init();
    service.get_queue_snapshot()
}

/// Retrieves the current 24-bin logarithmic visualizer frame.
/// Zero raw PCM samples cross this boundary.
#[frb(sync)]
pub fn bridge_get_visualizer_frame() -> VisualizerFrameDto {
    let service = crate::bridge::service::BridgeService::get_or_init();
    service.get_visualizer_frame()
}

/// Gracefully terminates worker threads and releases audio streams.
pub fn bridge_shutdown() -> Result<(), String> {
    let service = crate::bridge::service::BridgeService::get_or_init();
    service.shutdown()
}

// ---------------------------------------------------------------------------
// Workstream B4: Public Library Bridge API
// ---------------------------------------------------------------------------

/// Scans a directory, extracts metadata, reconciles the library index, and returns telemetry.
/// Executed asynchronously off the main audio thread.
pub fn bridge_scan_directory(path: String) -> Result<LibraryScanResultDto, String> {
    let service = crate::bridge::service::BridgeService::get_or_init();
    service.scan_directory(&path)
}

/// Returns aggregate entity counts in the library.
#[frb(sync)]
pub fn bridge_get_library_snapshot() -> LibrarySnapshotDto {
    let service = crate::bridge::service::BridgeService::get_or_init();
    service.get_library_snapshot()
}

/// Retrieves all indexed tracks sorted deterministically.
pub fn bridge_get_library_tracks() -> Vec<LibraryTrackDto> {
    let service = crate::bridge::service::BridgeService::get_or_init();
    service.get_library_tracks()
}

/// Retrieves all indexed albums sorted alphabetically.
pub fn bridge_get_library_albums() -> Vec<LibraryAlbumDto> {
    let service = crate::bridge::service::BridgeService::get_or_init();
    service.get_library_albums()
}

/// Retrieves all indexed artists sorted alphabetically.
pub fn bridge_get_library_artists() -> Vec<LibraryArtistDto> {
    let service = crate::bridge::service::BridgeService::get_or_init();
    service.get_library_artists()
}

/// Retrieves all tracks belonging to a given artist.
pub fn bridge_get_tracks_by_artist(artist_id: String) -> Result<Vec<LibraryTrackDto>, String> {
    let service = crate::bridge::service::BridgeService::get_or_init();
    service.get_tracks_by_artist(&artist_id)
}

/// Retrieves all tracks belonging to a given album.
pub fn bridge_get_tracks_by_album(album_id: String) -> Result<Vec<LibraryTrackDto>, String> {
    let service = crate::bridge::service::BridgeService::get_or_init();
    service.get_tracks_by_album(&album_id)
}

/// Searches tracks, albums, and artists with deterministic ranking.
pub fn bridge_search_library(query: String) -> Vec<LibraryTrackDto> {
    let service = crate::bridge::service::BridgeService::get_or_init();
    service.search_library(&query)
}

/// Replaces the playback queue with a single track and begins playback immediately.
pub fn bridge_play_track(track_id: String) -> Result<PlaybackSnapshotDto, String> {
    let service = crate::bridge::service::BridgeService::get_or_init();
    service.play_track(&track_id)
}

/// Replaces the playback queue with all tracks in an album and begins playback with track 1.
pub fn bridge_play_album(album_id: String) -> Result<PlaybackSnapshotDto, String> {
    let service = crate::bridge::service::BridgeService::get_or_init();
    service.play_album(&album_id)
}

/// Appends a library track to the current queue without interrupting playback.
pub fn bridge_add_track_to_queue(track_id: String) -> Result<QueueSnapshotDto, String> {
    let service = crate::bridge::service::BridgeService::get_or_init();
    service.add_track_to_queue(&track_id)
}

/// Appends all tracks from an album to the current queue without interrupting playback.
pub fn bridge_add_album_to_queue(album_id: String) -> Result<QueueSnapshotDto, String> {
    let service = crate::bridge::service::BridgeService::get_or_init();
    service.add_album_to_queue(&album_id)
}
