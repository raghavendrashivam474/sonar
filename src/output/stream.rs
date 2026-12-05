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
use std::thread::JoinHandle;
use std::time::Duration;

/// Default preallocated scratch buffer size for format conversion in real-time callbacks.
/// Fixed at 2048 samples (~46ms stereo audio at 44.1 kHz), safely exceeding typical
/// WASAPI/ALSA/AAudio period sizes (256-1024 frames) without any runtime allocation.
pub const RT_SCRATCH_BUFFER_CAPACITY: usize = 2048;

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

/// Hardened conversion helper for I16 audio callbacks without dynamic allocation.
///
/// Reads samples via `consumer.read_with_gain_or_silence()` into `scratch` in chunks,
/// converts them to `i16`, and writes to `data`.
#[inline]
pub fn render_i16_chunked(
    consumer: &mut PcmConsumer,
    data: &mut [i16],
    scratch: &mut [f32],
    gain: f32,
) {
    let scratch_cap = scratch.len();
    if scratch_cap == 0 {
        data.fill(0);
        return;
    }
    for chunk in data.chunks_mut(scratch_cap) {
        let slice = &mut scratch[..chunk.len()];
        consumer.read_with_gain_or_silence(slice, gain);
        for (dest, &src) in chunk.iter_mut().zip(slice.iter()) {
            *dest = f32_to_i16(src);
        }
    }
}

/// Hardened conversion helper for U16 audio callbacks without dynamic allocation.
///
/// Reads samples via `consumer.read_with_gain_or_silence()` into `scratch` in chunks,
/// converts them to `u16`, and writes to `data`.
#[inline]
pub fn render_u16_chunked(
    consumer: &mut PcmConsumer,
    data: &mut [u16],
    scratch: &mut [f32],
    gain: f32,
) {
    let scratch_cap = scratch.len();
    if scratch_cap == 0 {
        data.fill(32768);
        return;
    }
    for chunk in data.chunks_mut(scratch_cap) {
        let slice = &mut scratch[..chunk.len()];
        consumer.read_with_gain_or_silence(slice, gain);
        for (dest, &src) in chunk.iter_mut().zip(slice.iter()) {
            *dest = f32_to_u16(src);
        }
    }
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
            log::error!(target: "sonar::audio", "Audio output stream error: {err}");
        };

        // Real-time callback: reads from SPSC consumer, applies gain, writes to hardware slice.
        // Guaranteed zero dynamic heap allocation in all format paths.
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
                let mut scratch = vec![0.0_f32; RT_SCRATCH_BUFFER_CAPACITY];
                device.build_output_stream(
                    config,
                    move |data: &mut [i16], _: &cpal::OutputCallbackInfo| {
                        let gain = controls_cb.effective_gain();
                        render_i16_chunked(&mut consumer, data, &mut scratch, gain);
                    },
                    err_fn,
                    None,
                )
            }
            SampleFormat::U16 => {
                let mut scratch = vec![0.0_f32; RT_SCRATCH_BUFFER_CAPACITY];
                device.build_output_stream(
                    config,
                    move |data: &mut [u16], _: &cpal::OutputCallbackInfo| {
                        let gain = controls_cb.effective_gain();
                        render_u16_chunked(&mut consumer, data, &mut scratch, gain);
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
    running: Option<Arc<AtomicBool>>,
    playing_flag: Option<Arc<AtomicBool>>,
    worker: Option<JoinHandle<()>>,
}

impl MockAudioSink {
    /// Creates a new mock sink with the specified target format (without consumer draining).
    #[must_use]
    pub fn new(format: PcmFormat, initial_volume: f32) -> Self {
        Self {
            output_format: format,
            device_name: "Mock Test Sink".to_string(),
            controls: Arc::new(SharedAudioControls::new(initial_volume)),
            is_playing: false,
            running: None,
            playing_flag: None,
            worker: None,
        }
    }

    /// Creates a new mock sink with an active background consumer draining the ring buffer.
    ///
    /// Essential for automated stream-drain and lifecycle tests in headless CI environments.
    #[must_use]
    pub fn with_consumer(
        format: PcmFormat,
        initial_volume: f32,
        mut consumer: PcmConsumer,
    ) -> Self {
        let running = Arc::new(AtomicBool::new(true));
        let playing_flag = Arc::new(AtomicBool::new(false));

        let running_clone = Arc::clone(&running);
        let playing_clone = Arc::clone(&playing_flag);

        let worker = std::thread::Builder::new()
            .name("sonar-mock-sink-worker".to_string())
            .spawn(move || {
                let mut scratch = vec![0.0_f32; 1024];
                while running_clone.load(Ordering::Acquire) {
                    if playing_clone.load(Ordering::Acquire) {
                        let (read, _) = consumer.read_with_gain_or_silence(&mut scratch, 1.0);
                        if read == 0 {
                            std::thread::sleep(Duration::from_millis(5));
                        } else {
                            // Fast drain for tests with slight pacing to yield to decoder
                            std::thread::sleep(Duration::from_micros(500));
                        }
                    } else {
                        std::thread::sleep(Duration::from_millis(10));
                    }
                }
            })
            .ok();

        Self {
            output_format: format,
            device_name: "Mock Consuming Test Sink".to_string(),
            controls: Arc::new(SharedAudioControls::new(initial_volume)),
            is_playing: false,
            running: Some(running),
            playing_flag: Some(playing_flag),
            worker,
        }
    }
}

impl Drop for MockAudioSink {
    fn drop(&mut self) {
        if let Some(running) = self.running.take() {
            running.store(false, Ordering::Release);
        }
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

impl AudioSink for MockAudioSink {
    fn play(&mut self) -> Result<(), OutputError> {
        self.is_playing = true;
        if let Some(ref flag) = self.playing_flag {
            flag.store(true, Ordering::Release);
        }
        Ok(())
    }

    fn pause(&mut self) -> Result<(), OutputError> {
        self.is_playing = false;
        if let Some(ref flag) = self.playing_flag {
            flag.store(false, Ordering::Release);
        }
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
    use crate::pipeline::ring_buffer::new_spsc_buffer;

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

    #[test]
    fn test_mock_audio_sink_with_consumer_drains_buffer() {
        let fmt = PcmFormat::new(44100, 2);
        let (mut producer, consumer, monitor) = new_spsc_buffer(2048);
        let mut sink = MockAudioSink::with_consumer(fmt, 1.0, consumer);

        producer.write_samples(&[0.1, 0.2, 0.3, 0.4]);
        producer.mark_eof();

        assert!(!monitor.metrics().is_drained());
        sink.play().unwrap();

        // Wait up to 500ms for background consumer worker to drain samples
        let mut drained = false;
        for _ in 0..50 {
            if monitor.metrics().is_drained() {
                drained = true;
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
        }

        assert!(drained, "MockAudioSink failed to drain ring buffer");
        sink.pause().unwrap();
    }

    #[test]
    fn test_render_i16_chunked_zero_allocation_exact_and_oversized() {
        let (mut producer, mut consumer, _mon) = new_spsc_buffer(32);
        producer.write_samples(&[0.0, 0.5, -0.5, 1.0, -1.0]);

        // Test with scratch smaller than data slice to verify chunking loop
        let mut scratch = [0.0_f32; 2];
        let mut data = [0_i16; 6];
        render_i16_chunked(&mut consumer, &mut data, &mut scratch, 1.0);

        assert_eq!(data[0], 0);
        assert_eq!(data[1], 16384);
        assert_eq!(data[2], -16384);
        assert_eq!(data[3], 32767);
        assert_eq!(data[4], -32768);
        assert_eq!(data[5], 0); // Underrun / silence fill
    }

    #[test]
    fn test_render_u16_chunked_zero_allocation_exact_and_oversized() {
        let (mut producer, mut consumer, _mon) = new_spsc_buffer(32);
        producer.write_samples(&[0.0, 1.0, -1.0]);

        let mut scratch = [0.0_f32; 2];
        let mut data = [0_u16; 4];
        render_u16_chunked(&mut consumer, &mut data, &mut scratch, 1.0);

        assert_eq!(data[0], 32768); // Midpoint
        assert_eq!(data[1], 65535); // Max
        assert_eq!(data[2], 0); // Min
        assert_eq!(data[3], 32768); // Silence midpoint
    }

    #[test]
    fn test_render_i16_chunked_zero_capacity_scratch_fills_silence() {
        let (_producer, mut consumer, _mon) = new_spsc_buffer(8);
        let mut empty_scratch: [f32; 0] = [];
        let mut data = [99_i16; 4];
        render_i16_chunked(&mut consumer, &mut data, &mut empty_scratch, 1.0);
        assert_eq!(data, [0, 0, 0, 0]);
    }
}
