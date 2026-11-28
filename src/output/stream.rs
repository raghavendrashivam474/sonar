//! # SONAR — Audio Output Sink Abstraction & CPAL/WASAPI Implementation
//!
//! Provides the [`AudioSink`] trait for hardware-independent playback testing,
//! alongside the production [`CpalAudioSink`] which manages the real-time
//! CPAL stream and WASAPI output callback.

use crate::audio::host::init_default_host;
use crate::decoder::PcmFormat;
use crate::output::error::OutputError;
use crate::pipeline::ring_buffer::PcmConsumer;
use crate::pipeline::{f32_to_i16, f32_to_u16};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{SampleFormat, Stream, SupportedStreamConfig};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::Arc;

/// Shared atomic volume and mute controls accessed by both UI/controller
/// and the real-time CPAL callback.
#[derive(Debug)]
pub struct SharedAudioControls {
    volume_bits: AtomicU32,
    muted: AtomicBool,
}

impl SharedAudioControls {
    /// Creates audio controls with the specified initial volume (`0.0..=1.0`).
    #[must_use]
    pub fn new(initial_volume: f32) -> Self {
        let clamped = initial_volume.clamp(0.0, 1.0);
        Self {
            volume_bits: AtomicU32::new(clamped.to_bits()),
            muted: AtomicBool::new(false),
        }
    }

    /// Sets the playback volume (`0.0..=1.0`).
    pub fn set_volume(&self, volume: f32) {
        let clamped = volume.clamp(0.0, 1.0);
        self.volume_bits.store(clamped.to_bits(), Ordering::Release);
    }

    /// Returns the current volume (`0.0..=1.0`).
    #[must_use]
    pub fn volume(&self) -> f32 {
        f32::from_bits(self.volume_bits.load(Ordering::Acquire))
    }

    /// Toggles the mute state.
    pub fn toggle_mute(&self) {
        let current = self.muted.load(Ordering::Acquire);
        self.muted.store(!current, Ordering::Release);
    }

    /// Returns whether output is currently muted.
    #[must_use]
    pub fn is_muted(&self) -> bool {
        self.muted.load(Ordering::Acquire)
    }

    /// Computes the effective gain multiplier to apply in the callback.
    #[inline]
    #[must_use]
    pub fn effective_gain(&self) -> f32 {
        if self.is_muted() {
            0.0
        } else {
            self.volume()
        }
    }
}

/// Abstract audio output sink trait separating playback lifecycle from CPAL hardware.
pub trait AudioSink: Send {
    /// Starts or resumes audio rendering.
    fn play(&mut self) -> Result<(), OutputError>;
    /// Pauses audio rendering without releasing the stream.
    fn pause(&mut self) -> Result<(), OutputError>;
    /// Returns the negotiated output [`PcmFormat`] (sample rate and channels).
    fn output_format(&self) -> &PcmFormat;
    /// Returns the human-readable device name.
    fn device_name(&self) -> &str;
    /// Returns a reference to the shared audio controls.
    fn controls(&self) -> &Arc<SharedAudioControls>;
}

/// Production CPAL audio sink managing WASAPI output stream lifecycle.
pub struct CpalAudioSink {
    _stream: Stream,
    output_format: PcmFormat,
    device_name: String,
    controls: Arc<SharedAudioControls>,
}

impl CpalAudioSink {
    /// Opens the default output device and builds an output stream matching
    /// the requested format as closely as possible.
    pub fn open_default(
        requested_format: &PcmFormat,
        consumer: PcmConsumer,
        controls: Arc<SharedAudioControls>,
    ) -> Result<Self, OutputError> {
        let host = init_default_host();
        let device = host
            .default_output_device()
            .ok_or(OutputError::NoDeviceAvailable)?;

        let dev_name = device
            .description()
            .map(|desc| desc.name().to_string())
            .unwrap_or_else(|_| "Default Audio Device".to_string());

        Self::from_device(device, dev_name, requested_format, consumer, controls)
    }

    /// Builds a CPAL audio sink from an explicit device and negotiated config.
    pub fn from_device(
        device: cpal::Device,
        device_name: String,
        requested: &PcmFormat,
        mut consumer: PcmConsumer,
        controls: Arc<SharedAudioControls>,
    ) -> Result<Self, OutputError> {
        let supported_configs: Vec<cpal::SupportedStreamConfigRange> = device
            .supported_output_configs()
            .map_err(|e| OutputError::StreamBuildFailed(e.to_string()))?
            .collect();

        let selected_config = select_best_config(&supported_configs, requested)?;
        let sample_format = selected_config.sample_format();
        let config: cpal::StreamConfig = selected_config.into();

        let output_format = PcmFormat::new(config.sample_rate, config.channels);
        let controls_cb = Arc::clone(&controls);

        let err_fn = |err| {
            eprintln!("SONAR Audio Stream Error: {err}");
        };

        // Real-time callback: reads from SPSC consumer, applies gain, writes to hardware slice
        let stream = match sample_format {
            SampleFormat::F32 => device.build_output_stream(
                config,
                move |data: &mut [f32], _: &cpal::OutputCallbackInfo| {
                    let gain = controls_cb.effective_gain();
                    consumer.read_with_gain_or_silence(data, gain);
                },
                err_fn,
                None,
            ),
            SampleFormat::I16 => {
                let mut scratch = Vec::new();
                device.build_output_stream(
                    config,
                    move |data: &mut [i16], _: &cpal::OutputCallbackInfo| {
                        let gain = controls_cb.effective_gain();
                        if scratch.len() != data.len() {
                            scratch.resize(data.len(), 0.0);
                        }
                        consumer.read_with_gain_or_silence(&mut scratch, gain);
                        for (dest, &src) in data.iter_mut().zip(scratch.iter()) {
                            *dest = f32_to_i16(src);
                        }
                    },
                    err_fn,
                    None,
                )
            }
            SampleFormat::U16 => {
                let mut scratch = Vec::new();
                device.build_output_stream(
                    config,
                    move |data: &mut [u16], _: &cpal::OutputCallbackInfo| {
                        let gain = controls_cb.effective_gain();
                        if scratch.len() != data.len() {
                            scratch.resize(data.len(), 0.0);
                        }
                        consumer.read_with_gain_or_silence(&mut scratch, gain);
                        for (dest, &src) in data.iter_mut().zip(scratch.iter()) {
                            *dest = f32_to_u16(src);
                        }
                    },
                    err_fn,
                    None,
                )
            }
            other => {
                return Err(OutputError::UnsupportedConfiguration(format!(
                    "Unsupported CPAL sample format: {other:?}"
                )))
            }
        }
        .map_err(|e| OutputError::StreamBuildFailed(e.to_string()))?;

        Ok(Self {
            _stream: stream,
            output_format,
            device_name,
            controls,
        })
    }
}

impl AudioSink for CpalAudioSink {
    fn play(&mut self) -> Result<(), OutputError> {
        self._stream
            .play()
            .map_err(|e| OutputError::StreamControlFailed(e.to_string()))
    }

    fn pause(&mut self) -> Result<(), OutputError> {
        self._stream
            .pause()
            .map_err(|e| OutputError::StreamControlFailed(e.to_string()))
    }

    fn output_format(&self) -> &PcmFormat {
        &self.output_format
    }

    fn device_name(&self) -> &str {
        &self.device_name
    }

    fn controls(&self) -> &Arc<SharedAudioControls> {
        &self.controls
    }
}

/// Chooses the optimal supported configuration matching requested sample rate & channels.
pub fn select_best_config(
    ranges: &[cpal::SupportedStreamConfigRange],
    requested: &PcmFormat,
) -> Result<SupportedStreamConfig, OutputError> {
    if ranges.is_empty() {
        return Err(OutputError::UnsupportedConfiguration(
            "Device reported zero supported stream configurations".to_string(),
        ));
    }

    // 1. First priority: exact rate and exact channels in F32
    for range in ranges {
        if range.sample_format() == SampleFormat::F32
            && range.channels() == requested.channels
            && range.min_sample_rate() <= requested.sample_rate
            && range.max_sample_rate() >= requested.sample_rate
        {
            return Ok((*range).with_sample_rate(requested.sample_rate));
        }
    }

    // 2. Second priority: exact rate with stereo fallback in F32
    for range in ranges {
        if range.sample_format() == SampleFormat::F32
            && range.channels() == 2
            && range.min_sample_rate() <= requested.sample_rate
            && range.max_sample_rate() >= requested.sample_rate
        {
            return Ok((*range).with_sample_rate(requested.sample_rate));
        }
    }

    // 3. Third priority: exact rate in any sample format
    for range in ranges {
        if range.min_sample_rate() <= requested.sample_rate
            && range.max_sample_rate() >= requested.sample_rate
        {
            return Ok((*range).with_sample_rate(requested.sample_rate));
        }
    }

    // 4. Fallback: take the first configuration and clamp to its max sample rate
    let first = &ranges[0];
    let clamped_rate = requested
        .sample_rate
        .clamp(first.min_sample_rate(), first.max_sample_rate());
    Ok((*first).with_sample_rate(clamped_rate))
}

/// Hardware-independent mock audio sink for CI and automated unit testing.
pub struct MockAudioSink {
    output_format: PcmFormat,
    device_name: String,
    controls: Arc<SharedAudioControls>,
    pub is_playing: bool,
}

impl MockAudioSink {
    /// Creates a new mock sink with the specified target format.
    #[must_use]
    pub fn new(format: PcmFormat, initial_volume: f32) -> Self {
        Self {
            output_format: format,
            device_name: "Mock Test Sink".to_string(),
            controls: Arc::new(SharedAudioControls::new(initial_volume)),
            is_playing: false,
        }
    }
}

impl AudioSink for MockAudioSink {
    fn play(&mut self) -> Result<(), OutputError> {
        self.is_playing = true;
        Ok(())
    }

    fn pause(&mut self) -> Result<(), OutputError> {
        self.is_playing = false;
        Ok(())
    }

    fn output_format(&self) -> &PcmFormat {
        &self.output_format
    }

    fn device_name(&self) -> &str {
        &self.device_name
    }

    fn controls(&self) -> &Arc<SharedAudioControls> {
        &self.controls
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_shared_audio_controls_volume_and_mute() {
        let controls = SharedAudioControls::new(0.8);
        assert!((controls.volume() - 0.8).abs() < 1e-6);
        assert!((controls.effective_gain() - 0.8).abs() < 1e-6);
        assert!(!controls.is_muted());

        controls.set_volume(0.5);
        assert!((controls.volume() - 0.5).abs() < 1e-6);

        controls.toggle_mute();
        assert!(controls.is_muted());
        assert_eq!(controls.effective_gain(), 0.0);

        controls.toggle_mute();
        assert!(!controls.is_muted());
        assert!((controls.effective_gain() - 0.5).abs() < 1e-6);
    }

    #[test]
    fn test_mock_audio_sink_lifecycle() {
        let fmt = PcmFormat::new(44100, 2);
        let mut sink = MockAudioSink::new(fmt.clone(), 1.0);
        assert_eq!(sink.output_format(), &fmt);
        assert_eq!(sink.device_name(), "Mock Test Sink");
        assert!(!sink.is_playing);

        sink.play().unwrap();
        assert!(sink.is_playing);

        sink.pause().unwrap();
        assert!(!sink.is_playing);
    }
}
