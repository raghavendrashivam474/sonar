//! # SONAR — Playback Controller & Data Source Contract
//!
//! Orchestrates the decoder worker, audio sink, and real-time playback state machine.

use crate::decoder::{AudioFileMetadata, PcmFormat};
use crate::output::error::OutputError;
use crate::output::stream::{AudioSink, CpalAudioSink, MockAudioSink, SharedAudioControls};
use crate::pipeline::ring_buffer::{
    capacity_for_duration, new_spsc_buffer, PcmConsumer, RingBufferMonitor,
    DEFAULT_BUFFER_DURATION_MS,
};
use crate::playback::command::PlaybackCommand;
use crate::playback::state::{PlaybackSnapshot, PlaybackState};
use crate::playback::worker::DecoderWorker;
use std::path::{Path, PathBuf};
use std::sync::mpsc::SyncSender;
use std::sync::Arc;
use std::time::Duration;

/// Factory closure signature for injecting custom audio sinks (e.g. for deterministic CI testing).
pub type AudioSinkFactory = Arc<
    dyn Fn(
            &PcmFormat,
            PcmConsumer,
            Arc<SharedAudioControls>,
        ) -> Result<Box<dyn AudioSink>, OutputError>
        + Send
        + Sync,
>;

/// Trait abstracting playback state queries and command execution for the UI.
pub trait PlaybackDataSource: Send {
    /// Returns a non-blocking snapshot of current playback metrics.
    fn snapshot(&self) -> PlaybackSnapshot;

    /// Dispatches a playback command.
    fn execute(&mut self, cmd: PlaybackCommand) -> Result<(), String>;
}

/// The core playback coordinator managing active stream lifecycle and workers.
#[cfg_attr(feature = "flutter", flutter_rust_bridge::frb(opaque))]
pub struct PlaybackController {
    state: PlaybackState,
    current_path: Option<PathBuf>,
    metadata: Option<AudioFileMetadata>,
    worker: Option<DecoderWorker>,
    sink: Option<Box<dyn AudioSink>>,
    monitor: Option<RingBufferMonitor>,
    controls: Arc<SharedAudioControls>,
    mono_analysis_tx: Option<SyncSender<Vec<f32>>>,
    rendered_frames: u64,
    sink_factory: Option<AudioSinkFactory>,
}

impl PlaybackController {
    /// Creates a new [`PlaybackController`] with initial volume (`0.0..=1.0`) using the default CPAL audio output device.
    #[must_use]
    pub fn new(initial_volume: f32) -> Self {
        Self {
            state: PlaybackState::Empty,
            current_path: None,
            metadata: None,
            worker: None,
            sink: None,
            monitor: None,
            controls: Arc::new(SharedAudioControls::new(initial_volume)),
            mono_analysis_tx: None,
            rendered_frames: 0,
            sink_factory: None,
        }
    }

    /// Creates a new [`PlaybackController`] with a deterministic consuming mock audio sink for headless CI testing.
    #[must_use]
    pub fn new_mock(initial_volume: f32) -> Self {
        let factory: AudioSinkFactory = Arc::new(|format, consumer, controls| {
            Ok(Box::new(MockAudioSink::with_consumer(
                format.clone(),
                controls.volume(),
                consumer,
            )))
        });
        Self::with_sink_factory(initial_volume, factory)
    }

    /// Creates a new [`PlaybackController`] with a custom sink factory for explicit dependency injection.
    #[must_use]
    pub fn with_sink_factory(initial_volume: f32, sink_factory: AudioSinkFactory) -> Self {
        Self {
            state: PlaybackState::Empty,
            current_path: None,
            metadata: None,
            worker: None,
            sink: None,
            monitor: None,
            controls: Arc::new(SharedAudioControls::new(initial_volume)),
            mono_analysis_tx: None,
            rendered_frames: 0,
            sink_factory: Some(sink_factory),
        }
    }

    /// Registers an optional channel sender to tap mono PCM frames for visualization.
    pub fn set_analysis_sender(&mut self, tx: SyncSender<Vec<f32>>) {
        self.mono_analysis_tx = Some(tx);
    }

    /// Loads a local audio file using an explicit [`AudioSink`] (e.g. [`MockAudioSink`] for CI).
    pub fn load_file_with_sink<P: AsRef<Path>>(
        &mut self,
        path: P,
        sink: Box<dyn AudioSink>,
    ) -> Result<(), String> {
        let path_buf = path.as_ref().to_path_buf();
        self.stop_current();
        self.state = PlaybackState::Loading;

        let output_fmt = sink.output_format().clone();
        let cap = capacity_for_duration(
            output_fmt.sample_rate,
            output_fmt.channels,
            DEFAULT_BUFFER_DURATION_MS,
        );
        let (producer, _consumer, monitor) = new_spsc_buffer(cap);

        let (worker, probed_meta) = DecoderWorker::spawn_file(
            &path_buf,
            output_fmt,
            producer,
            self.mono_analysis_tx.clone(),
        )
        .map_err(|e| e.to_string())?;

        self.current_path = Some(path_buf);
        self.metadata = Some(probed_meta);
        self.worker = Some(worker);
        self.sink = Some(sink);
        self.monitor = Some(monitor);
        self.rendered_frames = 0;
        self.state = PlaybackState::Ready;
        Ok(())
    }

    /// Loads a local audio file and negotiates the audio stream.
    pub fn load_file<P: AsRef<Path>>(&mut self, path: P) -> Result<(), String> {
        let path_buf = path.as_ref().to_path_buf();
        self.stop_current();
        self.state = PlaybackState::Loading;

        let meta = crate::decoder::inspect_file(&path_buf).map_err(|e| e.to_string())?;
        let requested_format =
            crate::decoder::PcmFormat::new(meta.track.sample_rate, meta.track.channels);

        let cap = capacity_for_duration(
            requested_format.sample_rate,
            requested_format.channels,
            DEFAULT_BUFFER_DURATION_MS,
        );
        let (producer, consumer, monitor) = new_spsc_buffer(cap);

        let sink: Box<dyn AudioSink> = if let Some(ref factory) = self.sink_factory {
            factory(&requested_format, consumer, Arc::clone(&self.controls))
                .map_err(|e| e.to_string())?
        } else {
            Box::new(
                CpalAudioSink::open_default(
                    &requested_format,
                    consumer,
                    Arc::clone(&self.controls),
                )
                .map_err(|e| e.to_string())?,
            )
        };

        let output_fmt = sink.output_format().clone();
        let (worker, probed_meta) = DecoderWorker::spawn_file(
            &path_buf,
            output_fmt,
            producer,
            self.mono_analysis_tx.clone(),
        )
        .map_err(|e| e.to_string())?;

        self.current_path = Some(path_buf);
        self.metadata = Some(probed_meta);
        self.worker = Some(worker);
        self.sink = Some(sink);
        self.monitor = Some(monitor);
        self.rendered_frames = 0;
        self.state = PlaybackState::Ready;
        Ok(())
    }

    /// Loads an arbitrary decoder and custom audio sink (for unit tests).
    pub fn load_custom(
        &mut self,
        decoder: Box<dyn crate::decoder::AudioDecoder + Send>,
        sink: Box<dyn AudioSink>,
    ) {
        self.stop_current();

        let meta = decoder.metadata().clone();
        let out_fmt = sink.output_format().clone();
        let cap = capacity_for_duration(
            out_fmt.sample_rate,
            out_fmt.channels,
            DEFAULT_BUFFER_DURATION_MS,
        );
        let (producer, _consumer, monitor) = new_spsc_buffer(cap);

        let (worker, _) =
            DecoderWorker::spawn_custom(decoder, out_fmt, producer, self.mono_analysis_tx.clone());

        self.metadata = Some(meta);
        self.worker = Some(worker);
        self.sink = Some(sink);
        self.monitor = Some(monitor);
        self.rendered_frames = 0;
        self.state = PlaybackState::Ready;
    }

    /// Starts or resumes playback.
    pub fn play(&mut self) -> Result<(), String> {
        match self.state {
            PlaybackState::Ready | PlaybackState::Paused => {
                if let Some(ref mut sink) = self.sink {
                    sink.play().map_err(|e| e.to_string())?;
                    self.state = PlaybackState::Playing;
                    Ok(())
                } else {
                    Err("No audio sink available".to_string())
                }
            }
            PlaybackState::Playing => Ok(()),
            PlaybackState::Completed | PlaybackState::Stopped => {
                if let Some(ref path) = self.current_path.clone() {
                    self.load_file(path)?;
                    self.play()
                } else {
                    Err("No track loaded to replay".to_string())
                }
            }
            _ => Err(format!("Cannot play from state: {}", self.state)),
        }
    }

    /// Pauses active playback.
    pub fn pause(&mut self) -> Result<(), String> {
        if self.state == PlaybackState::Playing {
            if let Some(ref mut sink) = self.sink {
                sink.pause().map_err(|e| e.to_string())?;
                self.state = PlaybackState::Paused;
            }
        }
        Ok(())
    }

    /// Toggles between Play and Pause.
    pub fn toggle_play_pause(&mut self) -> Result<(), String> {
        match self.state {
            PlaybackState::Playing => self.pause(),
            PlaybackState::Paused
            | PlaybackState::Ready
            | PlaybackState::Completed
            | PlaybackState::Stopped => self.play(),
            _ => Ok(()),
        }
    }

    /// Stops playback and resets state.
    pub fn stop(&mut self) {
        self.stop_current();
        self.state = PlaybackState::Stopped;
    }

    fn stop_current(&mut self) {
        if let Some(ref mut worker) = self.worker {
            worker.stop();
        }
        self.worker = None;
        if let Some(ref mut sink) = self.sink {
            let _ = sink.pause();
        }
        self.sink = None;
        self.monitor = None;
    }

    /// Checks for authoritative EOF draining and transitions to Completed.
    pub fn update_lifecycle(&mut self) {
        if self.state == PlaybackState::Playing {
            if let Some(ref mon) = self.monitor {
                if mon.metrics().is_drained() {
                    self.state = PlaybackState::Completed;
                    if let Some(ref mut sink) = self.sink {
                        let _ = sink.pause();
                    }
                }
            }
        }
    }
}

impl PlaybackDataSource for PlaybackController {
    fn snapshot(&self) -> PlaybackSnapshot {
        let (elapsed, underruns, dev_name) = match (&self.sink, &self.monitor) {
            (Some(sink), Some(mon)) => {
                let total_samples = mon.metrics().total_samples_read();
                let ch = u64::from(sink.output_format().channels.max(1));
                let sr = f64::from(sink.output_format().sample_rate.max(1));
                let frames = total_samples / ch;
                let secs = (frames as f64) / sr;
                (
                    Duration::from_secs_f64(secs),
                    mon.metrics().underrun_count(),
                    sink.device_name().to_string(),
                )
            }
            _ => (Duration::ZERO, 0, "None".to_string()),
        };

        let total_duration = self
            .metadata
            .as_ref()
            .and_then(|m| m.duration_seconds.map(Duration::from_secs_f64));

        PlaybackSnapshot {
            state: self.state.clone(),
            metadata: self.metadata.clone(),
            elapsed,
            total_duration,
            volume: self.controls.volume(),
            is_muted: self.controls.is_muted(),
            device_name: dev_name,
            underruns,
        }
    }

    fn execute(&mut self, cmd: PlaybackCommand) -> Result<(), String> {
        match cmd {
            PlaybackCommand::Load(path) => self.load_file(path),
            PlaybackCommand::Play => self.play(),
            PlaybackCommand::Pause => self.pause(),
            PlaybackCommand::TogglePlayPause => self.toggle_play_pause(),
            PlaybackCommand::Stop => {
                self.stop();
                Ok(())
            }
            PlaybackCommand::SetVolume(v) => {
                self.controls.set_volume(v);
                Ok(())
            }
            PlaybackCommand::VolumeUp(delta) => {
                let current = self.controls.volume();
                self.controls.set_volume(current + delta);
                Ok(())
            }
            PlaybackCommand::VolumeDown(delta) => {
                let current = self.controls.volume();
                self.controls.set_volume(current - delta);
                Ok(())
            }
            PlaybackCommand::ToggleMute => {
                self.controls.toggle_mute();
                Ok(())
            }
            PlaybackCommand::Shutdown => {
                self.stop();
                Ok(())
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_controller_lifecycle_with_mock_sink() {
        let mut controller = PlaybackController::new_mock(0.8);
        assert_eq!(controller.snapshot().state, PlaybackState::Empty);

        let fixture = "tests/fixtures/sample.wav";
        controller.load_file(fixture).unwrap();
        assert_eq!(controller.snapshot().state, PlaybackState::Ready);

        controller.play().unwrap();
        assert_eq!(controller.snapshot().state, PlaybackState::Playing);

        controller.pause().unwrap();
        assert_eq!(controller.snapshot().state, PlaybackState::Paused);

        controller.play().unwrap();
        assert_eq!(controller.snapshot().state, PlaybackState::Playing);

        controller.stop();
        assert_eq!(controller.snapshot().state, PlaybackState::Stopped);
    }
}
