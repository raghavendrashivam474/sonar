//! # SONAR — Playback Controller & Data Source Contract
//!
//! Orchestrates the decoder worker, audio sink, and real-time playback state machine.

use crate::decoder::AudioFileMetadata;
use crate::output::stream::{AudioSink, CpalAudioSink, SharedAudioControls};
use crate::pipeline::ring_buffer::{
    capacity_for_duration, new_spsc_buffer, RingBufferMonitor, DEFAULT_BUFFER_DURATION_MS,
};
use crate::playback::command::PlaybackCommand;
use crate::playback::state::{PlaybackSnapshot, PlaybackState};
use crate::playback::worker::DecoderWorker;
use std::path::{Path, PathBuf};
use std::sync::mpsc::SyncSender;
use std::sync::Arc;
use std::time::Duration;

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
}

impl PlaybackController {
    /// Creates a new [`PlaybackController`] with initial volume (`0.0..=1.0`).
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

        let sink =
            CpalAudioSink::open_default(&requested_format, consumer, Arc::clone(&self.controls))
                .map_err(|e| e.to_string())?;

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
        self.sink = Some(Box::new(sink));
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
                let v = (self.controls.volume() + delta).clamp(0.0, 1.0);
                self.controls.set_volume(v);
                Ok(())
            }
            PlaybackCommand::VolumeDown(delta) => {
                let v = (self.controls.volume() - delta).clamp(0.0, 1.0);
                self.controls.set_volume(v);
                Ok(())
            }
            PlaybackCommand::ToggleMute => {
                self.controls.toggle_mute();
                Ok(())
            }
            PlaybackCommand::Shutdown => {
                self.stop_current();
                self.state = PlaybackState::Stopped;
                Ok(())
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::decoder::{PcmChunk, PcmFormat};
    use crate::output::stream::MockAudioSink;

    struct DummyDecoder {
        format: PcmFormat,
        metadata: AudioFileMetadata,
        chunks: Vec<PcmChunk>,
        index: usize,
    }

    impl crate::decoder::AudioDecoder for DummyDecoder {
        fn format(&self) -> &PcmFormat {
            &self.format
        }
        fn metadata(&self) -> &AudioFileMetadata {
            &self.metadata
        }
        fn total_frames(&self) -> Option<u64> {
            self.metadata.total_frames
        }
        fn next_chunk(&mut self) -> Result<Option<PcmChunk>, crate::decoder::DecoderError> {
            if self.index < self.chunks.len() {
                let c = self.chunks[self.index].clone();
                self.index += 1;
                Ok(Some(c))
            } else {
                Ok(None)
            }
        }
    }

    #[test]
    fn test_controller_lifecycle_with_mock_sink() {
        let fmt = PcmFormat::new(44100, 2);
        let meta = AudioFileMetadata {
            file_path: "test.wav".to_string(),
            container: crate::decoder::ContainerType::Wav,
            track: crate::decoder::TrackInfo {
                track_index: 0,
                codec: crate::decoder::CodecType::Pcm,
                sample_rate: 44100,
                channels: 2,
                bit_depth: Some(16),
                channel_layout: Some("Stereo".to_string()),
            },
            tags: crate::decoder::AudioTags::default(),
            duration_seconds: Some(1.0),
            total_frames: Some(44100),
        };

        let chunk = PcmChunk::new(fmt.clone(), vec![0.1; 2048], 1024, 0).unwrap();
        let decoder = Box::new(DummyDecoder {
            format: fmt.clone(),
            metadata: meta,
            chunks: vec![chunk],
            index: 0,
        });

        let sink = Box::new(MockAudioSink::new(fmt, 0.8));
        let mut controller = PlaybackController::new(0.8);

        controller.load_custom(decoder, sink);
        assert_eq!(controller.snapshot().state, PlaybackState::Ready);

        controller.execute(PlaybackCommand::Play).unwrap();
        assert_eq!(controller.snapshot().state, PlaybackState::Playing);

        controller.execute(PlaybackCommand::Pause).unwrap();
        assert_eq!(controller.snapshot().state, PlaybackState::Paused);

        controller.execute(PlaybackCommand::Play).unwrap();
        assert_eq!(controller.snapshot().state, PlaybackState::Playing);

        controller.execute(PlaybackCommand::Stop).unwrap();
        assert_eq!(controller.snapshot().state, PlaybackState::Stopped);
    }
}
