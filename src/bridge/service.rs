//! # SONAR — Bridge Coordinator & Actor Service
//!
//! Manages the lifecycle of a dedicated actor thread that exclusively owns
//! the single [PlaybackCoordinator] instance and [SpectrumAnalyzer].
//! All commands and state requests from FRB are marshaled over a channel,
//! ensuring absolute real-time thread safety and zero multi-controller conflicts.

use crate::application::PlaybackCoordinator;
use crate::bridge::dto::{PlaybackSnapshotDto, QueueSnapshotDto, VisualizerFrameDto};
use crate::decoder::inspect_file;
use crate::domain::identifiers::QueueEntryId;
use crate::domain::Track;
use crate::playback::{PlaybackCommand, PlaybackController, PlaybackDataSource};
use crate::visualization::{SpectrumAnalyzer, SpectrumState};
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, Sender, SyncSender};
use std::sync::{Arc, Mutex, OnceLock};
use std::thread::{self, JoinHandle};
use std::time::Duration;

enum BridgeMsg {
    ExecuteCommand {
        cmd: PlaybackCommand,
        resp: Sender<Result<(), String>>,
    },
    LoadFile {
        path: PathBuf,
        resp: Sender<Result<PlaybackSnapshotDto, String>>,
    },
    AddToQueue {
        path: PathBuf,
        resp: Sender<Result<QueueSnapshotDto, String>>,
    },
    PlayQueueEntry {
        entry_id: String,
        resp: Sender<Result<PlaybackSnapshotDto, String>>,
    },
    NextTrack {
        resp: Sender<Result<PlaybackSnapshotDto, String>>,
    },
    PreviousTrack {
        resp: Sender<Result<PlaybackSnapshotDto, String>>,
    },
    RemoveFromQueue {
        entry_id: String,
        resp: Sender<Result<QueueSnapshotDto, String>>,
    },
    ClearQueue {
        resp: Sender<Result<QueueSnapshotDto, String>>,
    },
    GetSnapshot {
        resp: Sender<PlaybackSnapshotDto>,
    },
    GetQueueSnapshot {
        resp: Sender<QueueSnapshotDto>,
    },
    Shutdown {
        resp: Sender<Result<(), String>>,
    },
}

/// Singleton handle coordinating Flutter requests to the background player actor.
pub struct BridgeService {
    cmd_tx: Sender<BridgeMsg>,
    spectrum_state: SpectrumState,
    _actor_handle: Mutex<Option<JoinHandle<()>>>,
}

static INSTANCE: OnceLock<Arc<BridgeService>> = OnceLock::new();

impl BridgeService {
    /// Initializes or retrieves the singleton [BridgeService]. Idempotent.
    pub fn get_or_init() -> Arc<Self> {
        INSTANCE
            .get_or_init(|| {
                let service = Self::spawn();
                Arc::new(service)
            })
            .clone()
    }

    /// Spawns the dedicated coordinator actor thread.
    fn spawn() -> Self {
        let (cmd_tx, cmd_rx) = mpsc::channel::<BridgeMsg>();
        let (analyzer, mono_tx) = SpectrumAnalyzer::spawn();
        let spectrum_state = analyzer.state.clone();

        let handle = thread::Builder::new()
            .name("sonar-bridge-coordinator".to_string())
            .spawn(move || {
                run_actor_loop(cmd_rx, mono_tx);
            })
            .expect("Failed to spawn bridge coordinator actor");

        Self {
            cmd_tx,
            spectrum_state,
            _actor_handle: Mutex::new(Some(handle)),
        }
    }

    /// Loads a local audio file and returns the updated snapshot.
    pub fn load_file(&self, path: &str) -> Result<PlaybackSnapshotDto, String> {
        let (resp_tx, resp_rx) = mpsc::channel();
        let path_buf = PathBuf::from(path);
        self.cmd_tx
            .send(BridgeMsg::LoadFile {
                path: path_buf,
                resp: resp_tx,
            })
            .map_err(|e| format!("Failed to dispatch LoadFile to bridge actor: {e}"))?;

        resp_rx
            .recv_timeout(Duration::from_secs(5))
            .map_err(|e| format!("Bridge actor timed out loading file: {e}"))?
    }

    /// Adds a file to the active playback queue.
    pub fn add_to_queue(&self, path: &str) -> Result<QueueSnapshotDto, String> {
        let (resp_tx, resp_rx) = mpsc::channel();
        let path_buf = PathBuf::from(path);
        self.cmd_tx
            .send(BridgeMsg::AddToQueue {
                path: path_buf,
                resp: resp_tx,
            })
            .map_err(|e| format!("Failed to dispatch AddToQueue: {e}"))?;

        resp_rx
            .recv_timeout(Duration::from_secs(5))
            .map_err(|e| format!("Bridge actor timed out adding to queue: {e}"))?
    }

    /// Selects and plays an entry from the queue by ID.
    pub fn play_queue_entry(&self, entry_id: &str) -> Result<PlaybackSnapshotDto, String> {
        let (resp_tx, resp_rx) = mpsc::channel();
        self.cmd_tx
            .send(BridgeMsg::PlayQueueEntry {
                entry_id: entry_id.to_string(),
                resp: resp_tx,
            })
            .map_err(|e| format!("Failed to dispatch PlayQueueEntry: {e}"))?;

        resp_rx
            .recv_timeout(Duration::from_secs(5))
            .map_err(|e| format!("Bridge actor timed out playing entry: {e}"))?
    }

    /// Advances to the next track in the queue.
    pub fn next_track(&self) -> Result<PlaybackSnapshotDto, String> {
        let (resp_tx, resp_rx) = mpsc::channel();
        self.cmd_tx
            .send(BridgeMsg::NextTrack { resp: resp_tx })
            .map_err(|e| format!("Failed to dispatch NextTrack: {e}"))?;

        resp_rx
            .recv_timeout(Duration::from_secs(5))
            .map_err(|e| format!("Bridge actor timed out on NextTrack: {e}"))?
    }

    /// Retreats to the previous track in the queue.
    pub fn previous_track(&self) -> Result<PlaybackSnapshotDto, String> {
        let (resp_tx, resp_rx) = mpsc::channel();
        self.cmd_tx
            .send(BridgeMsg::PreviousTrack { resp: resp_tx })
            .map_err(|e| format!("Failed to dispatch PreviousTrack: {e}"))?;

        resp_rx
            .recv_timeout(Duration::from_secs(5))
            .map_err(|e| format!("Bridge actor timed out on PreviousTrack: {e}"))?
    }

    /// Removes an entry from the queue by ID.
    pub fn remove_from_queue(&self, entry_id: &str) -> Result<QueueSnapshotDto, String> {
        let (resp_tx, resp_rx) = mpsc::channel();
        self.cmd_tx
            .send(BridgeMsg::RemoveFromQueue {
                entry_id: entry_id.to_string(),
                resp: resp_tx,
            })
            .map_err(|e| format!("Failed to dispatch RemoveFromQueue: {e}"))?;

        resp_rx
            .recv_timeout(Duration::from_secs(2))
            .map_err(|e| format!("Bridge actor timed out removing from queue: {e}"))?
    }

    /// Clears the entire queue.
    pub fn clear_queue(&self) -> Result<QueueSnapshotDto, String> {
        let (resp_tx, resp_rx) = mpsc::channel();
        self.cmd_tx
            .send(BridgeMsg::ClearQueue { resp: resp_tx })
            .map_err(|e| format!("Failed to dispatch ClearQueue: {e}"))?;

        resp_rx
            .recv_timeout(Duration::from_secs(2))
            .map_err(|e| format!("Bridge actor timed out clearing queue: {e}"))?
    }

    /// Executes a standard [PlaybackCommand].
    pub fn execute(&self, cmd: PlaybackCommand) -> Result<(), String> {
        let (resp_tx, resp_rx) = mpsc::channel();
        self.cmd_tx
            .send(BridgeMsg::ExecuteCommand { cmd, resp: resp_tx })
            .map_err(|e| format!("Failed to dispatch command to bridge actor: {e}"))?;

        resp_rx
            .recv_timeout(Duration::from_secs(2))
            .map_err(|e| format!("Bridge actor command execution timed out: {e}"))?
    }

    /// Retrieves an instantaneous playback snapshot.
    pub fn get_snapshot(&self) -> PlaybackSnapshotDto {
        let (resp_tx, resp_rx) = mpsc::channel();
        if self
            .cmd_tx
            .send(BridgeMsg::GetSnapshot { resp: resp_tx })
            .is_err()
        {
            return PlaybackSnapshotDto::empty();
        }

        resp_rx
            .recv_timeout(Duration::from_millis(500))
            .unwrap_or_else(|_| PlaybackSnapshotDto::empty())
    }

    /// Retrieves an instantaneous queue snapshot.
    pub fn get_queue_snapshot(&self) -> QueueSnapshotDto {
        let (resp_tx, resp_rx) = mpsc::channel();
        if self
            .cmd_tx
            .send(BridgeMsg::GetQueueSnapshot { resp: resp_tx })
            .is_err()
        {
            return QueueSnapshotDto::empty();
        }

        resp_rx
            .recv_timeout(Duration::from_millis(500))
            .unwrap_or_else(|_| QueueSnapshotDto::empty())
    }

    /// Retrieves the current 24-bin visualizer frame.
    pub fn get_visualizer_frame(&self) -> VisualizerFrameDto {
        let bars = self.spectrum_state.get_bars();
        VisualizerFrameDto::from_bars(&bars)
    }

    /// Gracefully terminates the coordinator actor and audio engine.
    pub fn shutdown(&self) -> Result<(), String> {
        let (resp_tx, resp_rx) = mpsc::channel();
        if self
            .cmd_tx
            .send(BridgeMsg::Shutdown { resp: resp_tx })
            .is_err()
        {
            return Ok(());
        }

        let _ = resp_rx.recv_timeout(Duration::from_secs(2));
        Ok(())
    }
}

fn run_actor_loop(cmd_rx: Receiver<BridgeMsg>, mono_tx: SyncSender<Vec<f32>>) {
    let mut controller = PlaybackController::new(1.0);
    controller.set_analysis_sender(mono_tx);
    let mut coordinator = PlaybackCoordinator::new(controller);

    loop {
        // Drain pending messages or block for up to 20ms to allow frequent lifecycle updates (~50Hz)
        match cmd_rx.recv_timeout(Duration::from_millis(20)) {
            Ok(BridgeMsg::ExecuteCommand { cmd, resp }) => {
                let res = coordinator.execute(cmd);
                let _ = resp.send(res);
            }
            Ok(BridgeMsg::LoadFile { path, resp }) => {
                let res = (|| {
                    let meta = inspect_file(&path).map_err(|e| e.to_string())?;
                    let track = Track::from_metadata(&meta).map_err(|e| e.to_string())?;
                    coordinator.clear_queue();
                    let entry_id = coordinator.push_track(track);
                    coordinator
                        .play_entry(&entry_id)
                        .map_err(|e| e.to_string())?;
                    Ok(PlaybackSnapshotDto::from_snapshot(
                        &coordinator.playback_snapshot(),
                    ))
                })();
                let _ = resp.send(res);
            }
            Ok(BridgeMsg::AddToQueue { path, resp }) => {
                let res = (|| {
                    let meta = inspect_file(&path).map_err(|e| e.to_string())?;
                    let track = Track::from_metadata(&meta).map_err(|e| e.to_string())?;
                    coordinator.push_track(track);
                    Ok(map_queue_snapshot(&coordinator.queue_snapshot()))
                })();
                let _ = resp.send(res);
            }
            Ok(BridgeMsg::PlayQueueEntry { entry_id, resp }) => {
                let res = (|| {
                    let q_id = QueueEntryId::new(&entry_id).map_err(|e| e.to_string())?;
                    coordinator.play_entry(&q_id).map_err(|e| e.to_string())?;
                    Ok(PlaybackSnapshotDto::from_snapshot(
                        &coordinator.playback_snapshot(),
                    ))
                })();
                let _ = resp.send(res);
            }
            Ok(BridgeMsg::NextTrack { resp }) => {
                let res = coordinator
                    .next()
                    .map(|()| PlaybackSnapshotDto::from_snapshot(&coordinator.playback_snapshot()))
                    .map_err(|e| e.to_string());
                let _ = resp.send(res);
            }
            Ok(BridgeMsg::PreviousTrack { resp }) => {
                let res = coordinator
                    .previous()
                    .map(|()| PlaybackSnapshotDto::from_snapshot(&coordinator.playback_snapshot()))
                    .map_err(|e| e.to_string());
                let _ = resp.send(res);
            }
            Ok(BridgeMsg::RemoveFromQueue { entry_id, resp }) => {
                let res = (|| {
                    let q_id = QueueEntryId::new(&entry_id).map_err(|e| e.to_string())?;
                    coordinator.remove_entry(&q_id).map_err(|e| e.to_string())?;
                    Ok(map_queue_snapshot(&coordinator.queue_snapshot()))
                })();
                let _ = resp.send(res);
            }
            Ok(BridgeMsg::ClearQueue { resp }) => {
                coordinator.clear_queue();
                let _ = resp.send(Ok(map_queue_snapshot(&coordinator.queue_snapshot())));
            }
            Ok(BridgeMsg::GetSnapshot { resp }) => {
                coordinator.update_lifecycle();
                let snap = PlaybackSnapshotDto::from_snapshot(&coordinator.playback_snapshot());
                let _ = resp.send(snap);
            }
            Ok(BridgeMsg::GetQueueSnapshot { resp }) => {
                let snap = map_queue_snapshot(&coordinator.queue_snapshot());
                let _ = resp.send(snap);
            }
            Ok(BridgeMsg::Shutdown { resp }) => {
                let _ = coordinator.execute(PlaybackCommand::Shutdown);
                let _ = resp.send(Ok(()));
                break;
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {
                // Periodically update lifecycle for authoritative stream draining and auto-advancement
                coordinator.update_lifecycle();
            }
            Err(mpsc::RecvTimeoutError::Disconnected) => {
                // Sender dropped, terminate coordinator loop cleanly
                let _ = coordinator.execute(PlaybackCommand::Shutdown);
                break;
            }
        }
    }
}

fn map_queue_snapshot(snap: &crate::application::QueueSnapshot) -> QueueSnapshotDto {
    QueueSnapshotDto {
        entries: snap
            .entries
            .iter()
            .map(|e| crate::bridge::dto::QueueEntryDto {
                id: e.id.to_string(),
                track_id: e.track.id.to_string(),
                title: e.track.title.clone(),
                artist: "Unknown Artist".to_string(),
                album: None,
                duration_ms: e.track.duration.map(|d| d.as_millis() as u64).unwrap_or(0),
                uri: e.track.source.uri().to_string(),
                position: e.position,
                is_current: e.is_current,
            })
            .collect(),
        current_entry_id: snap.current_entry_id.as_ref().map(|id| id.to_string()),
        current_index: snap.current_index,
        can_advance: snap.can_advance,
        can_retreat: snap.can_retreat,
        total_tracks: snap.total_tracks,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_bridge_service_singleton_initialization() {
        let service1 = BridgeService::get_or_init();
        let service2 = BridgeService::get_or_init();
        assert!(Arc::ptr_eq(&service1, &service2));
    }

    #[test]
    fn test_bridge_service_get_snapshot_nonblocking() {
        let service = BridgeService::get_or_init();
        let snapshot = service.get_snapshot();
        assert!(!snapshot.state.is_empty());
    }

    #[test]
    fn test_bridge_service_queue_snapshot_empty_initially() {
        let service = BridgeService::get_or_init();
        let queue_snap = service.get_queue_snapshot();
        assert_eq!(queue_snap.total_tracks, 0);
    }

    #[test]
    fn test_bridge_service_visualizer_frame_returns_24_bins() {
        let service = BridgeService::get_or_init();
        let frame = service.get_visualizer_frame();
        assert_eq!(frame.magnitudes.len(), 24);
    }

    #[test]
    fn test_bridge_service_execute_volume_and_mute() {
        let service = BridgeService::get_or_init();
        let res_vol = service.execute(PlaybackCommand::SetVolume(0.8));
        assert!(res_vol.is_ok());
        let res_mute = service.execute(PlaybackCommand::ToggleMute);
        assert!(res_mute.is_ok());
        let snap = service.get_snapshot();
        assert_eq!(snap.volume, 0.8);
    }

    #[test]
    fn test_bridge_service_load_nonexistent_file_returns_error() {
        let service = BridgeService::get_or_init();
        let res = service.load_file("non_existent_file_12345.wav");
        assert!(res.is_err());
    }
}
