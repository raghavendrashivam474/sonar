# SONAR S6.0.1 — Audio Engine & Real-Time Safety Audit

**Sprint ID:** S6.0.1  
**Audit Baseline Commit:** `1e284cc6e2c94515597f477f11c7054f00017249` (`v-0.0.5`)  
**Scope:** `src/decoder/`, `src/pipeline/`, `src/playback/`, `src/output/`, and `src/visualization/`  
**Primary Standards:** Real-Time Safety (zero allocation, lock-free, bounded execution in audio callback), Symphonia Demuxing, Lock-Free SPSC Buffer Invariants.

---

## 1. End-to-End Playback Data-Flow Trace

The verified SONAR audio playback path operates across four distinct execution threads:

```text
Local Audio File (.wav, .flac, .mp3, .ogg)
   │
   ▼  [Thread 2: Decoder Worker Thread (src/playback/worker.rs)]
Symphonia Demuxer (FormatReader::next_packet())
   │
   ▼
Symphonia Decoder (Decoder::decode())
   │
   ▼
AudioBufferRef -> convert_audio_buffer() -> PcmChunk
   │
   ▼
PcmAdapter::adapt_chunk()
   ├── Step 1: Channel Matrix Conversion (adapt_channels_slice)
   ├── Step 2: Stateful Linear Interpolation Resampling (resample_phase tracking)
   └── Step 3: Mono Tap Extraction -> SyncSender::try_send() -> [Thread 3: FFT Thread]
   │
   ▼
PcmProducer::write_samples() (src/pipeline/ring_buffer.rs)
   │
   ▼  [Lock-Free Shared Memory: Bounded SPSC Ring Buffer (AtomicU32)]
PcmConsumer::read_with_gain_or_silence() (src/pipeline/ring_buffer.rs)
   │
   ▼  [Thread 4: CPAL / WASAPI Real-Time Callback (src/output/stream.rs)]
SharedAudioControls::effective_gain() -> Hardware Output Buffer (F32 / I16 / U16)
   │
   ▼
Operating System Audio Endpoint (DAC / Speakers / Headphones)
```

### 1.1 Stage-by-Stage Verification

* **File Loading & Probing (`src/decoder/format.rs`):**
  * Uses `symphonia::default::get_probe().format()` to sniff file container signatures (RIFF/WAV, fLaC, ID3/MP3, OggS).
  * Resolves the default audio track descriptor (`TrackInfo`), extracting codec type, sample rate, channels, bit depth, and duration.
* **Incremental Decoding (`src/decoder/stream.rs`):**
  * Packets are read sequentially via `reader.next_packet()`. Only packets matching `track_id` are decoded.
  * Employs `convert_audio_buffer()` which maintains a reusable `SampleBuffer<f32>` to avoid per-packet heap allocations.
  * Emits standardized, validated `PcmChunk` instances with verified finite samples (no `NaN`, no `Inf`).
* **Format & Rate Adaptation (`src/pipeline/adapter.rs`):**
  * `PcmAdapter` bridges source `PcmFormat` to negotiated output `PcmFormat`.
  * **Channel Adaptation:** Mono to Stereo duplicates samples; Stereo to Mono averages `0.5 * (L + R)`; Multichannel (>2) folds even channels to Left and odd channels to Right, preserving all acoustic energy without clipping or dropping channels.
  * **Sample-Rate Conversion:** When rates differ (e.g., 44.1 kHz to 48.0 kHz), it performs continuous stateful linear interpolation across chunk boundaries using `prev_frame` and `resample_phase` carryover. Tested to 1-sample precision over 44,100 frames.
* **Ring Buffer Bridge (`src/pipeline/ring_buffer.rs`):**
  * Single-Producer Single-Consumer (SPSC) ring buffer with bounded capacity (default: 250 ms of audio frames).
  * Storage uses `Box<[AtomicU32]>` holding IEEE-754 `f32.to_bits()`.
  * Thread safety achieved purely via atomic release-acquire fences (`write_pos`, `read_pos`). Zero mutexes. Zero `unsafe` blocks.
  * **Overrun Protection:** Never overwrites unread samples. If full, backpressure counter is incremented, and `write_samples` returns early. Worker thread sleeps for 5 ms to allow consumer drain.
  * **Underrun Protection:** If consumer requests more samples than available, missing slots are padded with silence (`0.0`), and an atomic underrun counter is incremented.
* **Real-Time Output Rendering (`src/output/stream.rs`):**
  * `CpalAudioSink` initializes default WASAPI output stream via `cpal::Host::default_output_device()`.
  * Selects optimal configuration preferring native `F32` matching device sample rate and channels.
  * Audio callback invokes `consumer.read_with_gain_or_silence(data, gain)`, scaling samples by atomic volume and applying `-1.0..=1.0` clamping.

---

## 2. Concurrency & Threading Model Review

| Thread Name | Owner / Origin | Scheduling Priority | Workload | Synchronization Primitives Used | Real-Time Safe? |
| :--- | :--- | :--- | :--- | :--- | :--- |
| **Main / UI Thread** | `src/main.rs` & `src/tui/app.rs` | Normal OS Priority | Terminal rendering (~30 FPS), keyboard polling (`crossterm::event::poll`), command dispatch. | Non-blocking `player.snapshot()`, atomic volume writes via `SharedAudioControls`. | N/A (UI) |
| **Decoder Worker** | `src/playback/worker.rs` | Background Thread | Symphonia demuxing, decoding, sample rate linear interpolation, channel mixing. | Atomic `is_cancelled` flag, `mpsc::channel` for stop signal, 5ms backpressure sleep. | N/A (Worker) |
| **Spectrum Analyzer** | `src/visualization/analyzer.rs` | Background Thread | 1024-point Hann windowing, Radix-2 Cooley-Tukey FFT, logarithmic bin grouping. | `SyncSender::try_send()` (non-blocking drops), 24 `AtomicU32` frequency bins. | N/A (Viz) |
| **Audio Output Callback** | CPAL / OS Driver (WASAPI/DirectSound) | High / Real-Time Priority | SPSC ring buffer drain, volume scaling, hardware buffer copy. | Lock-free atomics (`AtomicUsize`, `AtomicU32`, `AtomicU64`). Zero mutexes. | **YES (F32 path)** |

---

## 3. Real-Time Safety Review (Audio Callback)

Under real-time audio programming standards, the audio callback executed by the OS audio driver must finish within strict microsecond deadlines. Any unbounded operation triggers an audible glitch (buffer underrun/xrun).

### Callback Verification Checklist

* **Zero Mutex Locking:** No `std::sync::Mutex`, `RwLock`, or `parking-lot` primitives in the audio path.
* **Zero Disk or File I/O:** File operations occur exclusively on the decoder worker thread.
* **Zero Network Requests:** Fully isolated from networking.
* **Zero Unbounded Iteration:** Loops strictly bounded by hardware buffer slice length (`data.len()`).
* **Zero Memory Allocation:** **PARTIAL PASS.** Native `F32` callback is zero-allocation. However, `I16` and `U16` format fallback paths exhibit a transient allocation defect on stream start (see `FINDING-AUDIO-01` below).
* **Zero Blocking Console I/O:** **PASS** in callback. Error callback closure prints via `eprintln!`, but normal rendering callback contains no logging.

---

## 4. Technical Audit Findings & Remediation Proposals

### Finding ID: `FINDING-AUDIO-01`
* **Severity:** Medium (Real-Time Safety Violation on Non-F32 Hardware)
* **Affected File:** `src/output/stream.rs:151-185`
* **Component:** `CpalAudioSink::from_device` (`I16` and `U16` callback closures)
* **Observed Behavior:**
  ```rust
  let mut scratch = Vec::new();
  device.build_output_stream(config, move |data: &mut [i16], _| {
      if scratch.len() != data.len() {
          scratch.resize(data.len(), 0.0); // <-- HEAP ALLOCATION INSIDE CALLBACK
      }
      consumer.read_with_gain_or_silence(&mut scratch, gain);
      // ...
  });

```

* **Evidence:** `scratch` is initialized empty outside the closure, then dynamically resized inside the real-time closure on the first callback execution.
* **Impact:** On Windows devices that do not support native `f32` streams (falling back to `i16`), the audio callback allocates heap memory upon startup, creating a risk of initial glitching.
* **Remediation:** Pre-allocate `scratch` with maximum possible buffer capacity prior to passing it into `build_output_stream()`, or initialize `scratch` to `vec![0.0; config.buffer_size]` before stream creation.
* **Recommended Sprint:** S6.0.2 / S6.1

---

### Finding ID: `FINDING-AUDIO-02`

* **Severity:** Low (Architectural Hygiene / Embedding Leak)
* **Affected Files:** `src/output/stream.rs:136`, `src/playback/worker.rs:107`
* **Component:** Error reporting in worker and stream error closures
* **Observed Behavior:** Direct calls to `eprintln!("SONAR Audio Stream Error: {err}")` and `eprintln!("Decoder error in worker thread: {e}")`.
* **Evidence:** Detected during Block 10 static scan (2 occurrences outside `cli` and `tui`).
* **Impact:** In a Flutter desktop or Android mobile environment where standard error is redirected or unavailable, error strings are lost to console output rather than being propagated to the UI or logging subsystem.
* **Remediation:** Route background errors through an internal event bus, channel, or formal `log::error!` / `tracing` macros.
* **Recommended Sprint:** S6.0.2

---

### Finding ID: `FINDING-AUDIO-03`

* **Severity:** Low (Feature Limitation / Architectural Gap)
* **Affected Files:** `src/decoder/stream.rs`, `src/playback/controller.rs`, `src/playback/command.rs`
* **Component:** Audio Decoder & Playback Transport State Machine
* **Observed Behavior:** Neither `AudioDecoder` nor `PlaybackController` provides an API for time-based seeking (`seek(position: Duration)`).
* **Evidence:** `PlaybackCommand` contains only `Load`, `Play`, `Pause`, `TogglePlayPause`, `Stop`, `SetVolume`, `VolumeUp`, `VolumeDown`, `ToggleMute`, and `Shutdown`.
* **Impact:** Mobile and desktop frontends cannot provide an interactive playback progress slider (scrubber).
* **Remediation:** Extend `AudioDecoder` trait with `fn seek(&mut self, target_frame: u64) -> Result<(), DecoderError>`, delegating to `Symphonia::FormatReader::seek()`. Clear SPSC ring buffer and resample state upon seek.
* **Recommended Sprint:** S6.2 (Transport & Queue Enhancements)

```