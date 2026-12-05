//! # SONAR — Playback Domain Model & State Machine Contract
//!
//! Pure domain representation of playback state and transitions.
//! Decoupled from hardware audio sinks, ring buffers, and decoder workers.
//!
//! Reconciles deterministically with the engine's canonical [`crate::playback::PlaybackState`].

use crate::domain::errors::PlaybackDomainError;
use crate::domain::identifiers::TrackId;
use std::fmt;

/// High-level playback state representation in the music domain.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PlaybackDomainState {
    /// No track is active or selected.
    Empty,
    /// Track selected and prepared; playback has not commenced.
    Ready,
    /// Audio is actively playing.
    Playing,
    /// Playback is suspended; current position is retained.
    Paused,
    /// Playback was stopped; stream position is reset.
    Stopped,
}

impl fmt::Display for PlaybackDomainState {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Empty => write!(f, "Empty"),
            Self::Ready => write!(f, "Ready"),
            Self::Playing => write!(f, "Playing"),
            Self::Paused => write!(f, "Paused"),
            Self::Stopped => write!(f, "Stopped"),
        }
    }
}

/// Transition events that advance the domain playback state machine.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PlaybackTransitionEvent {
    /// A track was selected into the active playback context.
    TrackSelected(TrackId),
    /// Active track was unloaded or queue was cleared.
    TrackUnloaded,
    /// Start or resume playback.
    Play,
    /// Suspend active playback.
    Pause,
    /// Stop active playback and reset position.
    Stop,
    /// Active track reached authoritative EOF.
    TrackFinished,
}

impl fmt::Display for PlaybackTransitionEvent {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TrackSelected(id) => write!(f, "TrackSelected({id})"),
            Self::TrackUnloaded => write!(f, "TrackUnloaded"),
            Self::Play => write!(f, "Play"),
            Self::Pause => write!(f, "Pause"),
            Self::Stop => write!(f, "Stop"),
            Self::TrackFinished => write!(f, "TrackFinished"),
        }
    }
}

/// Domain playback context coupling playback state with active track identity.
///
/// Invariant: In `Empty`, `current_track` is always `None`.
/// In `Ready`, `Playing`, `Paused`, and `Stopped`, `current_track` is always `Some(TrackId)`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlaybackContext {
    state: PlaybackDomainState,
    current_track: Option<TrackId>,
}

impl Default for PlaybackContext {
    fn default() -> Self {
        Self::empty()
    }
}

impl PlaybackContext {
    /// Constructs an empty playback context.
    #[must_use]
    pub const fn empty() -> Self {
        Self {
            state: PlaybackDomainState::Empty,
            current_track: None,
        }
    }

    /// Constructs a context with an initialized ready track.
    #[must_use]
    pub const fn ready(track: TrackId) -> Self {
        Self {
            state: PlaybackDomainState::Ready,
            current_track: Some(track),
        }
    }

    /// Current domain playback state.
    #[must_use]
    pub const fn state(&self) -> PlaybackDomainState {
        self.state
    }

    /// Current active track identifier, if any.
    #[must_use]
    pub fn current_track(&self) -> Option<&TrackId> {
        self.current_track.as_ref()
    }

    /// Evaluates and executes a state transition event.
    ///
    /// # Errors
    /// Returns [`PlaybackDomainError::InvalidTransition`] if the transition is prohibited.
    pub fn handle_event(
        &mut self,
        event: PlaybackTransitionEvent,
    ) -> Result<(), PlaybackDomainError> {
        match (&self.state, event) {
            // Transitions from Empty
            (PlaybackDomainState::Empty, PlaybackTransitionEvent::TrackSelected(id)) => {
                self.current_track = Some(id);
                self.state = PlaybackDomainState::Ready;
                Ok(())
            }
            (PlaybackDomainState::Empty, PlaybackTransitionEvent::TrackUnloaded) => Ok(()),

            // Transitions from Ready
            (PlaybackDomainState::Ready, PlaybackTransitionEvent::Play) => {
                self.state = PlaybackDomainState::Playing;
                Ok(())
            }
            (PlaybackDomainState::Ready, PlaybackTransitionEvent::TrackSelected(id)) => {
                self.current_track = Some(id);
                self.state = PlaybackDomainState::Ready;
                Ok(())
            }
            (PlaybackDomainState::Ready, PlaybackTransitionEvent::TrackUnloaded) => {
                self.current_track = None;
                self.state = PlaybackDomainState::Empty;
                Ok(())
            }
            (PlaybackDomainState::Ready, PlaybackTransitionEvent::Stop) => {
                self.state = PlaybackDomainState::Stopped;
                Ok(())
            }

            // Transitions from Playing
            (PlaybackDomainState::Playing, PlaybackTransitionEvent::Pause) => {
                self.state = PlaybackDomainState::Paused;
                Ok(())
            }
            (PlaybackDomainState::Playing, PlaybackTransitionEvent::Stop) => {
                self.state = PlaybackDomainState::Stopped;
                Ok(())
            }
            (PlaybackDomainState::Playing, PlaybackTransitionEvent::TrackFinished) => {
                self.state = PlaybackDomainState::Stopped;
                Ok(())
            }
            (PlaybackDomainState::Playing, PlaybackTransitionEvent::TrackSelected(id)) => {
                self.current_track = Some(id);
                self.state = PlaybackDomainState::Ready;
                Ok(())
            }
            (PlaybackDomainState::Playing, PlaybackTransitionEvent::TrackUnloaded) => {
                self.current_track = None;
                self.state = PlaybackDomainState::Empty;
                Ok(())
            }

            // Transitions from Paused
            (PlaybackDomainState::Paused, PlaybackTransitionEvent::Play) => {
                self.state = PlaybackDomainState::Playing;
                Ok(())
            }
            (PlaybackDomainState::Paused, PlaybackTransitionEvent::Stop) => {
                self.state = PlaybackDomainState::Stopped;
                Ok(())
            }
            (PlaybackDomainState::Paused, PlaybackTransitionEvent::TrackSelected(id)) => {
                self.current_track = Some(id);
                self.state = PlaybackDomainState::Ready;
                Ok(())
            }
            (PlaybackDomainState::Paused, PlaybackTransitionEvent::TrackUnloaded) => {
                self.current_track = None;
                self.state = PlaybackDomainState::Empty;
                Ok(())
            }

            // Transitions from Stopped
            (PlaybackDomainState::Stopped, PlaybackTransitionEvent::Play) => {
                if self.current_track.is_some() {
                    self.state = PlaybackDomainState::Playing;
                    Ok(())
                } else {
                    Err(PlaybackDomainError::NoTrackSelected)
                }
            }
            (PlaybackDomainState::Stopped, PlaybackTransitionEvent::TrackSelected(id)) => {
                self.current_track = Some(id);
                self.state = PlaybackDomainState::Ready;
                Ok(())
            }
            (PlaybackDomainState::Stopped, PlaybackTransitionEvent::TrackUnloaded) => {
                self.current_track = None;
                self.state = PlaybackDomainState::Empty;
                Ok(())
            }

            // Invalid combinations
            (current, invalid_event) => Err(PlaybackDomainError::InvalidTransition {
                from: current.to_string(),
                event: invalid_event.to_string(),
            }),
        }
    }
}

// Deterministic mappings to/from engine PlaybackState
impl From<PlaybackDomainState> for crate::playback::PlaybackState {
    fn from(domain_state: PlaybackDomainState) -> Self {
        match domain_state {
            PlaybackDomainState::Empty => Self::Empty,
            PlaybackDomainState::Ready => Self::Ready,
            PlaybackDomainState::Playing => Self::Playing,
            PlaybackDomainState::Paused => Self::Paused,
            PlaybackDomainState::Stopped => Self::Stopped,
        }
    }
}

impl TryFrom<&crate::playback::PlaybackState> for PlaybackDomainState {
    type Error = PlaybackDomainError;

    fn try_from(engine_state: &crate::playback::PlaybackState) -> Result<Self, Self::Error> {
        match engine_state {
            crate::playback::PlaybackState::Empty => Ok(Self::Empty),
            crate::playback::PlaybackState::Loading | crate::playback::PlaybackState::Ready => {
                Ok(Self::Ready)
            }
            crate::playback::PlaybackState::Playing => Ok(Self::Playing),
            crate::playback::PlaybackState::Paused => Ok(Self::Paused),
            crate::playback::PlaybackState::Stopped | crate::playback::PlaybackState::Completed => {
                Ok(Self::Stopped)
            }
            crate::playback::PlaybackState::Error(msg) => {
                Err(PlaybackDomainError::InvalidOperation {
                    reason: format!("Engine error state cannot map to pure domain state: {msg}"),
                })
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn context_lifecycle_transitions() {
        let mut ctx = PlaybackContext::empty();
        assert_eq!(ctx.state(), PlaybackDomainState::Empty);
        assert!(ctx.current_track().is_none());

        // Empty -> Ready via TrackSelected
        let t1 = TrackId::new("trk-1").unwrap();
        ctx.handle_event(PlaybackTransitionEvent::TrackSelected(t1.clone()))
            .unwrap();
        assert_eq!(ctx.state(), PlaybackDomainState::Ready);
        assert_eq!(ctx.current_track(), Some(&t1));

        // Ready -> Playing via Play
        ctx.handle_event(PlaybackTransitionEvent::Play).unwrap();
        assert_eq!(ctx.state(), PlaybackDomainState::Playing);

        // Playing -> Paused via Pause
        ctx.handle_event(PlaybackTransitionEvent::Pause).unwrap();
        assert_eq!(ctx.state(), PlaybackDomainState::Paused);

        // Paused -> Playing via Play (resume)
        ctx.handle_event(PlaybackTransitionEvent::Play).unwrap();
        assert_eq!(ctx.state(), PlaybackDomainState::Playing);

        // Playing -> Stopped via Stop
        ctx.handle_event(PlaybackTransitionEvent::Stop).unwrap();
        assert_eq!(ctx.state(), PlaybackDomainState::Stopped);

        // Stopped -> Playing via Play (replay)
        ctx.handle_event(PlaybackTransitionEvent::Play).unwrap();
        assert_eq!(ctx.state(), PlaybackDomainState::Playing);

        // Playing -> Stopped via TrackFinished
        ctx.handle_event(PlaybackTransitionEvent::TrackFinished)
            .unwrap();
        assert_eq!(ctx.state(), PlaybackDomainState::Stopped);

        // Stopped -> Empty via TrackUnloaded
        ctx.handle_event(PlaybackTransitionEvent::TrackUnloaded)
            .unwrap();
        assert_eq!(ctx.state(), PlaybackDomainState::Empty);
        assert!(ctx.current_track().is_none());
    }

    #[test]
    fn invalid_transitions_rejected() {
        let mut ctx = PlaybackContext::empty();

        // Cannot Play from Empty
        let err = ctx.handle_event(PlaybackTransitionEvent::Play).unwrap_err();
        assert_eq!(
            err,
            PlaybackDomainError::InvalidTransition {
                from: "Empty".to_string(),
                event: "Play".to_string(),
            }
        );

        // Cannot Pause from Empty
        let err = ctx
            .handle_event(PlaybackTransitionEvent::Pause)
            .unwrap_err();
        assert_eq!(
            err,
            PlaybackDomainError::InvalidTransition {
                from: "Empty".to_string(),
                event: "Pause".to_string(),
            }
        );
    }

    #[test]
    fn engine_state_bidirectional_mapping() {
        assert_eq!(
            crate::playback::PlaybackState::from(PlaybackDomainState::Playing),
            crate::playback::PlaybackState::Playing
        );

        let d_ready =
            PlaybackDomainState::try_from(&crate::playback::PlaybackState::Ready).unwrap();
        assert_eq!(d_ready, PlaybackDomainState::Ready);

        let d_loading =
            PlaybackDomainState::try_from(&crate::playback::PlaybackState::Loading).unwrap();
        assert_eq!(d_loading, PlaybackDomainState::Ready);

        let d_completed =
            PlaybackDomainState::try_from(&crate::playback::PlaybackState::Completed).unwrap();
        assert_eq!(d_completed, PlaybackDomainState::Stopped);

        let err = PlaybackDomainState::try_from(&crate::playback::PlaybackState::Error(
            "Device lost".to_string(),
        ))
        .unwrap_err();
        assert!(err.to_string().contains("Device lost"));
    }
}
