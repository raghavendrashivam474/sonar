//! # SONAR — Bridge Coordinator & Actor Service
//!
//! Manages the lifecycle of a dedicated actor thread that exclusively owns
//! the single [`PlaybackController`] instance and [`SpectrumAnalyzer`].
//! All commands and state requests from FRB are marshaled over a channel,
//! ensuring absolute real-time thread safety and zero multi-controller conflicts.

use crate::bridge::dto::{PlaybackSnapshotDto, VisualizerFrameDto};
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
    GetSnapshot {
        resp: Sender<PlaybackSnapshotDto>,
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
    /// Initializes or retrieves the singleton [`BridgeService`]. Idempotent.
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

    /// Executes a standard [`PlaybackCommand`].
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

    loop {
        // Drain pending messages or block for up to 20ms to allow frequent lifecycle updates (~50Hz)
        match cmd_rx.recv_timeout(Duration::from_millis(20)) {
            Ok(BridgeMsg::ExecuteCommand { cmd, resp }) => {
                let res = controller.execute(cmd);
                let _ = resp.send(res);
            }
            Ok(BridgeMsg::LoadFile { path, resp }) => {
                let res = controller
                    .load_file(&path)
                    .map(|()| PlaybackSnapshotDto::from_snapshot(&controller.snapshot()));
                let _ = resp.send(res);
            }
            Ok(BridgeMsg::GetSnapshot { resp }) => {
                controller.update_lifecycle();
                let snap = PlaybackSnapshotDto::from_snapshot(&controller.snapshot());
                let _ = resp.send(snap);
            }
            Ok(BridgeMsg::Shutdown { resp }) => {
                let _ = controller.execute(PlaybackCommand::Shutdown);
                let _ = resp.send(Ok(()));
                break;
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {
                // Periodically update lifecycle for authoritative stream draining
                controller.update_lifecycle();
            }
            Err(mpsc::RecvTimeoutError::Disconnected) => {
                // Sender dropped, terminate coordinator loop cleanly
                let _ = controller.execute(PlaybackCommand::Shutdown);
                break;
            }
        }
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
        // Snapshot should return a valid state representation
        assert!(!snapshot.state.is_empty());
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
