//! # SONAR — Application Playback Coordinator
//!
//! Central application-level component that orchestrates the domain [Queue],
//! [PlaybackContext], and the audio execution authority [PlaybackController].

use crate::application::errors::ApplicationError;
use crate::application::snapshot::{QueueEntrySnapshot, QueueSnapshot};
use crate::decoder::AudioDecoder;
use crate::domain::identifiers::{QueueEntryId, TrackId};
use crate::domain::playback::{PlaybackContext, PlaybackTransitionEvent};
use crate::domain::queue::Queue;
use crate::domain::track::{Track, TrackSource};
use crate::output::stream::AudioSink;
use crate::playback::{
    PlaybackCommand, PlaybackController, PlaybackDataSource, PlaybackSnapshot, PlaybackState,
};
use std::collections::HashMap;

/// Application coordinator governing queue state, track registry, and audio execution.
#[cfg_attr(feature = "flutter", flutter_rust_bridge::frb(opaque))]
pub struct PlaybackCoordinator {
    queue: Queue,
    tracks: HashMap<TrackId, Track>,
    context: PlaybackContext,
    controller: PlaybackController,
    last_error: Option<String>,
}

impl PlaybackCoordinator {
    /// Constructs a new [PlaybackCoordinator] wrapping a single canonical [PlaybackController].
    #[must_use]
    pub fn new(controller: PlaybackController) -> Self {
        Self {
            queue: Queue::new(),
            tracks: HashMap::new(),
            context: PlaybackContext::empty(),
            controller,
            last_error: None,
        }
    }

    /// Accessor for the inner controller (e.g. for custom audio configuration / analysis).
    pub fn controller_mut(&mut self) -> &mut PlaybackController {
        &mut self.controller
    }

    /// Accessor for the inner controller.
    #[must_use]
    pub fn controller(&self) -> &PlaybackController {
        &self.controller
    }

    /// Most recent error encountered during asynchronous or lifecycle operations.
    #[must_use]
    pub fn last_error(&self) -> Option<&str> {
        self.last_error.as_deref()
    }

    /// Clears any cached error state.
    pub fn clear_error(&mut self) {
        self.last_error = None;
    }

    // ------------------------------------------------------------------------
    // Queue Mutation Operations
    // ------------------------------------------------------------------------

    /// Adds a track to the end of the queue and registers its metadata.
    pub fn push_track(&mut self, track: Track) -> QueueEntryId {
        let track_id = track.id.clone();
        self.tracks.insert(track_id.clone(), track);
        self.queue.push(track_id)
    }

    /// Adds multiple tracks to the end of the queue and registers their metadata.
    pub fn extend_tracks(&mut self, tracks: Vec<Track>) -> Vec<QueueEntryId> {
        let mut ids = Vec::with_capacity(tracks.len());
        for track in tracks {
            ids.push(self.push_track(track));
        }
        ids
    }

    /// Removes an entry from the queue by its unique [QueueEntryId].
    ///
    /// If the removed entry is currently playing, advances playback to the new current entry
    /// if available, or stops playback if the queue is emptied.
    pub fn remove_entry(&mut self, entry_id: &QueueEntryId) -> Result<(), ApplicationError> {
        let is_removing_current = match self.queue.current_entry() {
            Some(cur) => cur.id == *entry_id,
            None => false,
        };

        self.queue.remove_by_id(entry_id)?;

        if is_removing_current {
            if let Some(new_current) = self.queue.current_entry().cloned() {
                // Advance playback to the newly focused entry
                let _ = self.load_and_play_track_id(&new_current.track_id);
            } else {
                // Queue became empty
                self.controller.stop();
                let _ = self
                    .context
                    .handle_event(PlaybackTransitionEvent::TrackUnloaded);
            }
        }

        Ok(())
    }

    /// Reorders an entry from `from_index` to `to_index`.
    pub fn move_entry(
        &mut self,
        from_index: usize,
        to_index: usize,
    ) -> Result<(), ApplicationError> {
        self.queue.move_entry(from_index, to_index)?;
        Ok(())
    }

    /// Clears the entire queue and resets playback.
    pub fn clear_queue(&mut self) {
        self.controller.stop();
        self.queue.clear();
        let _ = self
            .context
            .handle_event(PlaybackTransitionEvent::TrackUnloaded);
    }

    // ------------------------------------------------------------------------
    // Playback Navigation & Control Operations
    // ------------------------------------------------------------------------

    /// Explicitly selects and plays a queue entry by [QueueEntryId].
    pub fn play_entry(&mut self, entry_id: &QueueEntryId) -> Result<(), ApplicationError> {
        self.queue.set_current_entry(entry_id)?;
        let entry = self.queue.current_entry().cloned().ok_or_else(|| {
            ApplicationError::Engine("Queue entry not found after selection".to_string())
        })?;
        self.load_and_play_track_id(&entry.track_id)
    }

    /// Starts or resumes playback of the current track.
    pub fn play(&mut self) -> Result<(), ApplicationError> {
        if self.queue.is_empty() {
            return Err(ApplicationError::Queue(
                crate::domain::errors::QueueError::EmptyQueue,
            ));
        }

        // If no entry is currently active, select the first one
        if self.queue.current_entry().is_none() {
            if let Some(first) = self.queue.select_first().cloned() {
                return self.load_and_play_track_id(&first.track_id);
            }
        }

        self.controller.play().map_err(ApplicationError::Engine)?;
        let _ = self.context.handle_event(PlaybackTransitionEvent::Play);
        Ok(())
    }

    /// Pauses active playback.
    pub fn pause(&mut self) -> Result<(), ApplicationError> {
        self.controller.pause().map_err(ApplicationError::Engine)?;
        let _ = self.context.handle_event(PlaybackTransitionEvent::Pause);
        Ok(())
    }

    /// Toggles between Play and Pause.
    pub fn toggle_play_pause(&mut self) -> Result<(), ApplicationError> {
        match self.controller.snapshot().state {
            PlaybackState::Playing => self.pause(),
            _ => self.play(),
        }
    }

    /// Stops playback and resets stream position.
    pub fn stop(&mut self) {
        self.controller.stop();
        let _ = self.context.handle_event(PlaybackTransitionEvent::Stop);
    }

    /// Advances to the next track in the queue (non-wrapping).
    #[allow(clippy::should_implement_trait)]
    pub fn next(&mut self) -> Result<(), ApplicationError> {
        if !self.queue.can_advance() {
            return Err(ApplicationError::NavigationBoundary(
                "Already at the end of the queue".to_string(),
            ));
        }

        if let Some(next_entry) = self.queue.advance_next().cloned() {
            self.load_and_play_track_id(&next_entry.track_id)
        } else {
            Err(ApplicationError::NavigationBoundary(
                "No next entry available".to_string(),
            ))
        }
    }

    /// Retreats to the previous track in the queue (non-wrapping).
    pub fn previous(&mut self) -> Result<(), ApplicationError> {
        if !self.queue.can_retreat() {
            return Err(ApplicationError::NavigationBoundary(
                "Already at the beginning of the queue".to_string(),
            ));
        }

        if let Some(prev_entry) = self.queue.retreat_previous().cloned() {
            self.load_and_play_track_id(&prev_entry.track_id)
        } else {
            Err(ApplicationError::NavigationBoundary(
                "No previous entry available".to_string(),
            ))
        }
    }

    // ------------------------------------------------------------------------
    // Autonomous Lifecycle & Track Completion Handling
    // ------------------------------------------------------------------------

    /// Evaluates stream buffer draining and performs automatic queue advancement.
    pub fn update_lifecycle(&mut self) {
        self.controller.update_lifecycle();

        let engine_state = self.controller.snapshot().state;
        if engine_state == PlaybackState::Completed {
            if self.queue.can_advance() {
                // Advance to next entry
                if let Some(next_entry) = self.queue.advance_next().cloned() {
                    if let Err(e) = self.load_and_play_track_id(&next_entry.track_id) {
                        // Advancement failed: stop controller to avoid looping
                        self.last_error = Some(format!("Failed to auto-advance: {e}"));
                        self.controller.stop();
                        let _ = self.context.handle_event(PlaybackTransitionEvent::Stop);
                    }
                }
            } else {
                // End of queue reached: stop cleanly without wrapping
                let _ = self
                    .context
                    .handle_event(PlaybackTransitionEvent::TrackFinished);
                self.controller.stop();
            }
        }
    }

    // ------------------------------------------------------------------------
    // Custom Decoders & Hardware-Independent Testing
    // ------------------------------------------------------------------------

    /// Loads an arbitrary decoder and custom audio sink for an explicit queue entry.
    /// Used for deterministic unit and integration tests without physical audio hardware.
    pub fn load_custom_entry(
        &mut self,
        entry_id: &QueueEntryId,
        decoder: Box<dyn AudioDecoder + Send>,
        sink: Box<dyn AudioSink>,
    ) -> Result<(), ApplicationError> {
        self.queue.set_current_entry(entry_id)?;
        let entry = self
            .queue
            .current_entry()
            .cloned()
            .ok_or_else(|| ApplicationError::Engine("Queue entry not found".to_string()))?;

        self.controller.load_custom(decoder, sink);
        let _ = self
            .context
            .handle_event(PlaybackTransitionEvent::TrackSelected(entry.track_id));
        Ok(())
    }

    // ------------------------------------------------------------------------
    // Snapshots & Telemetry
    // ------------------------------------------------------------------------

    /// Non-blocking query returning the current queue snapshot.
    #[must_use]
    pub fn queue_snapshot(&self) -> QueueSnapshot {
        let entries = self
            .queue
            .entries()
            .iter()
            .enumerate()
            .filter_map(|(idx, entry)| {
                let track = self.tracks.get(&entry.track_id)?.clone();
                let is_current = match self.queue.current_entry() {
                    Some(cur) => cur.id == entry.id,
                    None => false,
                };
                Some(QueueEntrySnapshot {
                    id: entry.id.clone(),
                    track,
                    position: idx,
                    is_current,
                })
            })
            .collect::<Vec<_>>();

        QueueSnapshot {
            current_entry_id: self.queue.current_entry().map(|e| e.id.clone()),
            current_index: self.queue.current_index(),
            can_advance: self.queue.can_advance(),
            can_retreat: self.queue.can_retreat(),
            total_tracks: entries.len(),
            entries,
        }
    }

    /// Non-blocking query returning the current playback engine snapshot.
    #[must_use]
    pub fn playback_snapshot(&self) -> PlaybackSnapshot {
        self.controller.snapshot()
    }

    /// Pure domain playback context.
    #[must_use]
    pub fn playback_context(&self) -> &PlaybackContext {
        &self.context
    }

    // ------------------------------------------------------------------------
    // Private Helpers
    // ------------------------------------------------------------------------

    fn load_and_play_track_id(&mut self, track_id: &TrackId) -> Result<(), ApplicationError> {
        let track = self
            .tracks
            .get(track_id)
            .cloned()
            .ok_or_else(|| ApplicationError::TrackNotFound(track_id.to_string()))?;

        match &track.source {
            TrackSource::LocalFile { path } => {
                self.controller.load_file(path).map_err(|e| {
                    self.last_error = Some(e.clone());
                    ApplicationError::Engine(e)
                })?;
            }
            TrackSource::Provider { uri, .. } => {
                return Err(ApplicationError::Engine(format!(
                    "Streaming provider playback not supported yet: {uri}"
                )));
            }
        }

        // Transition domain state machine
        let _ = self
            .context
            .handle_event(PlaybackTransitionEvent::TrackSelected(track_id.clone()));
        self.controller.play().map_err(ApplicationError::Engine)?;
        let _ = self.context.handle_event(PlaybackTransitionEvent::Play);

        Ok(())
    }
}

impl PlaybackDataSource for PlaybackCoordinator {
    fn snapshot(&self) -> PlaybackSnapshot {
        self.controller.snapshot()
    }

    fn execute(&mut self, cmd: PlaybackCommand) -> Result<(), String> {
        match cmd {
            PlaybackCommand::Play => self.play().map_err(|e| e.to_string()),
            PlaybackCommand::Pause => self.pause().map_err(|e| e.to_string()),
            PlaybackCommand::TogglePlayPause => self.toggle_play_pause().map_err(|e| e.to_string()),
            PlaybackCommand::Stop => {
                self.stop();
                Ok(())
            }
            _ => self.controller.execute(cmd),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::identifiers::TrackId;
    use crate::domain::playback::PlaybackDomainState;
    use crate::domain::track::{Track, TrackSource};

    fn make_test_track(id: &str, title: &str, path: &str) -> Track {
        Track::new(
            TrackId::new(id).unwrap(),
            title,
            TrackSource::local(path).unwrap(),
        )
        .unwrap()
    }

    #[test]
    fn test_coordinator_queue_push_and_snapshot() {
        let controller = PlaybackController::new(1.0);
        let mut coordinator = PlaybackCoordinator::new(controller);

        let t1 = make_test_track("trk-1", "Track One", "track1.wav");
        let t2 = make_test_track("trk-2", "Track Two", "track2.wav");

        let q1 = coordinator.push_track(t1);
        let q2 = coordinator.push_track(t2);

        let snap = coordinator.queue_snapshot();
        assert_eq!(snap.total_tracks, 2);
        assert_eq!(snap.entries[0].id, q1);
        assert_eq!(snap.entries[1].id, q2);
        assert_eq!(snap.current_entry_id, None);
        assert!(!snap.can_advance);
        assert!(!snap.can_retreat);
    }

    #[test]
    fn test_coordinator_navigation_boundary_checks() {
        let controller = PlaybackController::new(1.0);
        let mut coordinator = PlaybackCoordinator::new(controller);

        let t1 = make_test_track("trk-1", "Track One", "track1.wav");
        coordinator.push_track(t1);

        // Cannot retreat or advance from initial empty pointer
        assert!(coordinator.previous().is_err());
        assert!(coordinator.next().is_err());
    }

    #[test]
    fn test_coordinator_clear_queue() {
        let controller = PlaybackController::new(1.0);
        let mut coordinator = PlaybackCoordinator::new(controller);

        coordinator.push_track(make_test_track("trk-1", "Track One", "track1.wav"));
        coordinator.push_track(make_test_track("trk-2", "Track Two", "track2.wav"));
        assert_eq!(coordinator.queue_snapshot().total_tracks, 2);

        coordinator.clear_queue();
        assert_eq!(coordinator.queue_snapshot().total_tracks, 0);
        assert_eq!(
            coordinator.playback_context().state(),
            PlaybackDomainState::Empty
        );
    }
}
