# SONAR — S4 Engineering & Verification Report
**Sprint:** S4 — Realtime Playback & Terminal Experience (`FIRST SOUND`)  
**Repository:** https://github.com/raghavendrashivam474/sonar.git  
**Baseline:** `v-0.0.3` (`88ad4c7`)  
**Proposed Release:** `v-0.0.4`  
**Platform:** Windows 10/11 x64 (WASAPI via CPAL)  

---

## 1. Executive Summary

Sprint S4 (`FIRST SOUND`) transforms SONAR from a diagnostic and offline audio-decoding utility into a full real-time terminal music player. S4 introduces a lock-free bounded Single-Producer Single-Consumer (SPSC) audio pipeline, real-time CPAL/WASAPI output stream orchestration, an interactive terminal user interface built on `ratatui` and `crossterm`, and a live 24-band Radix-2 FFT frequency spectrum visualizer.

All S1–S3 architectural contracts and application-owned interfaces (`AudioDecoder`, `AudioFileMetadata`, `PcmChunk`, `PcmFormat`, `DecoderError`) have been preserved without modification.

---

## 2. Starting Repository State & Inherited Work

### 2.1 Starting Baseline
- **Branch:** `feature/s4-realtime-playback` branched directly off `v-0.0.3` (`88ad4c7`).
- **Inherited Uncommitted Work:**
  - `src/pipeline/`: `PcmAdapter` and bounded lock-free SPSC ring buffer (`ring_buffer.rs`).
  - `src/output/`: `AudioSink` trait, `CpalAudioSink`, `MockAudioSink`, and `SharedAudioControls`.
  - `src/playback/`: `PlaybackState`, `PlaybackCommand`, `DecoderWorker`, and `PlaybackController`.
  - `src/tui/`: `Theme`, `TerminalGuard` (RAII restoration), `view.rs` layout, and `app.rs` event loop.
  - `src/visualization/`: Radix-2 Cooley-Tukey FFT (`fft.rs`) and `SpectrumAnalyzer` (`analyzer.rs`).
  - `docs/decisions/`: `ADR-0004` (Realtime Playback Architecture) and `ADR-0005` (Terminal UI Architecture).

### 2.2 Existing Defects Discovered & Fixed
1. **CLI Compilation Blocker (`src/cli/commands.rs`)**:
   - **Defect A:** Unimported `PathBuf` reference on line 78 (`error[E0433]`).
   - **Defect B:** Direct `.next()` invocation on generic `I: IntoIterator` parameter (`error[E0599]`) after `args` had already been collected into `items: Vec<String>`.
   - **Defect C:** Construction of `CliCommand::Play` variant not declared in `enum CliCommand` (`error[E0599]`), and missing dispatch arm in `execute_command`.
   - **Resolution:** Added `CliCommand::Play { file_path: String }` matching the existing `Inspect`/`Decode` convention, validated the `<FILE>` argument via `items`, wired `execute_play(&file_path)` to spawn `SpectrumAnalyzer`, initialize `PlaybackController`, load the file, start playback, and launch `run_app()`, and added unit tests for `play` parsing.
2. **Silent MP3 Fixture (`tests/fixtures/sample.mp3`)**:
   - **Defect:** The S3 MP3 fixture contained 1,152 frames of digital silence (`Peak: 0.0000`, `RMS: -inf dBFS`).
   - **Resolution:** Updated `tests/fixtures/generate_fixtures.py` and regenerated `tests/fixtures/sample.mp3` with a deterministic 0.25-second 440 Hz stereo sinusoidal tone (`11,025` frames, `Peak: 0.6338`, `RMS: -9.03 dBFS`), recording provenance in `tests/fixtures/PROVENANCE.md`.

---

## 3. Components Implemented & Files Inventory

### 3.1 Files Modified
- `Cargo.toml` & `Cargo.lock` — Added `ratatui = "0.29"` and `crossterm = "0.28"`.
- `src/lib.rs` — Exported `output`, `pipeline`, `playback`, `tui`, and `visualization` modules; updated `SPRINT_ID` to `"SONAR-S4"`.
- `src/cli/commands.rs` — Added `CliCommand::Play`, `execute_play`, updated help usage, and added parser unit tests.
- `tests/fixtures/generate_fixtures.py` — Added deterministic MP3 fixture synthesis.
- `tests/fixtures/sample.mp3` — Audible 440 Hz stereo MP3 fixture.
- `tests/fixtures/PROVENANCE.md` — Updated MP3 asset documentation.

### 3.2 Files Created
- `src/pipeline/mod.rs`, `src/pipeline/adapter.rs`, `src/pipeline/ring_buffer.rs`
- `src/output/mod.rs`, `src/output/error.rs`, `src/output/stream.rs`
- `src/playback/mod.rs`, `src/playback/command.rs`, `src/playback/state.rs`, `src/playback/worker.rs`, `src/playback/controller.rs`
- `src/tui/mod.rs`, `src/tui/theme.rs`, `src/tui/terminal.rs`, `src/tui/view.rs`, `src/tui/app.rs`
- `src/visualization/mod.rs`, `src/visualization/fft.rs`, `src/visualization/analyzer.rs`
- `tests/playback_tests.rs`
- `docs/decisions/ADR-0004-REALTIME-PLAYBACK-ARCHITECTURE.md`
- `docs/decisions/ADR-0005-TERMINAL-UI-ARCHITECTURE.md`
- `docs/development/S4-ARCHITECTURE.md`
- `docs/development/S4-IMPLEMENTATION-PLAN.md`
- `docs/development/S4-INITIAL-REPOSITORY-AUDIT.md`
- `docs/development/S4-CURRENT-STATE-REPORT.md`
- `docs/development/S4-ENGINEERING-REPORT.md`

---

## 4. Architecture & ADR References

- **ADR-0004 (`docs/decisions/ADR-0004-REALTIME-PLAYBACK-ARCHITECTURE.md`)**: Documents the lock-free `AtomicU32` SPSC ring buffer, producer-side PCM adaptation, `AudioSink` abstraction, and real-time callback safety invariants.
- **ADR-0005 (`docs/decisions/ADR-0005-TERMINAL-UI-ARCHITECTURE.md`)**: Documents `ratatui`/`crossterm` adoption, `TerminalGuard` RAII restoration, `PlaybackDataSource` UI decoupling, and in-crate Radix-2 FFT visualization.

### 4.1 New Dependencies & Rationale
- `ratatui = "0.29"`: Industry-standard immediate-mode Rust TUI library supporting headless `TestBackend` verification.
- `crossterm = "0.28"`: Native Windows console API integration for non-blocking keyboard events and alternate screen management.
- Zero external ring-buffer or FFT crates were required; both are implemented in-crate with 100% safe Rust and deterministic unit tests.

---

## 5. Playback Threading, Ring Buffer & Output Compatibility

1. **Threading Model**:
   - **UI / Main Thread**: Runs `tui::run_app` at ~30 FPS (`33 ms` poll tick), polling `crossterm` events and sending `PlaybackCommand`s to `PlaybackController`.
   - **Decoder Worker Thread (`sonar-decoder-worker`)**: Owns `Box<dyn AudioDecoder + Send>`, incrementally calls `next_chunk()`, adapts PCM format via `PcmAdapter`, writes to `PcmProducer` with 2 ms sleep backpressure when full, and sends mono chunks via `try_send` to the spectrum analyzer.
   - **CPAL Real-Time Callback Thread**: Reads adapted `f32` samples from `PcmConsumer`, multiplies by atomic volume/mute state from `SharedAudioControls`, converts to target device sample format (`f32`, `i16`, or `u16`), and fills silence (`0.0`) on underrun.
   - **Spectrum Analyzer Thread (`sonar-spectrum-analyzer`)**: Applies a 1024-sample Hann window, executes an in-place Radix-2 Cooley-Tukey FFT, maps magnitudes into 24 logarithmic frequency bars, and applies exponential attack/decay smoothing.
2. **Ring Buffer Design & Capacity**:
   - Sized via `capacity_for_duration(sample_rate, channels, 250)` (~250 ms buffer, e.g., 24,000 samples at 48 kHz stereo).
   - Backed by `Box<[AtomicU32]>` storing IEEE-754 `f32::to_bits()` with `Acquire`/`Release` cursor ordering.
3. **Output Device Compatibility**:
   - Queries supported device configurations, preferring exact sample rate and channel matches, or falling back to the device default stream configuration while `PcmAdapter` handles channel mixing (mono-to-stereo, stereo-to-mono, multichannel folding) and linear sample-rate interpolation.

---

## 6. Verification & Hardware Evidence

### 6.1 Automated Verification Commands & Results
All verification checks were executed on Windows 11 x64:

```text
cargo fmt --all -- --check                                  -> PASS (0 diffs)
cargo clippy --all-targets --all-features -- -D warnings    -> PASS (0 warnings, 0 errors)
cargo test --all-targets                                    -> PASS (82/82 tests passing)
cargo build --release                                       -> PASS (optimized binary produced)

```

**Test Suite Breakdown (82 Total):**

* `src/lib.rs` unit tests: 63 passed
* `src/main.rs` unit tests: 1 passed
* `tests/decoder_tests.rs`: 12 passed
* `tests/diagnostics_tests.rs`: 3 passed
* `tests/playback_tests.rs`: 3 passed (multi-format WAV/FLAC/OGG/MP3 lifecycle, FFT spectrum energy verification, volume clamping)

### 6.2 Windows Hardware Verification

* **Host:** Windows 10/11 x64 (WASAPI)
* **Enumerated Devices:**
* `[0] Speakers (Realtek(R) Audio)`
* `[1] Headphones (Realtek(R) Audio)` `[Default, 48000 Hz, 2 ch, F32]`


* **Diagnostics (`sonar doctor`):** Healthy (0 warnings).

---

## 7. Component Verification Status Table

| Component | Status | Verification Evidence |
| --- | --- | --- |
| **CLI Play** | COMPLETE | `src/cli/commands.rs` (`test_parse_play_valid_and_missing_arg`, `sonar --help`) |
| **Playback controller** | COMPLETE | `src/playback/controller.rs` (`test_controller_lifecycle_with_mock_sink`) |
| **Decoder worker** | COMPLETE | `src/playback/worker.rs` (`test_multiformat_playback_lifecycle_with_mock_sink`) |
| **PCM adapter** | COMPLETE | `src/pipeline/adapter.rs` (5 unit tests covering mono/stereo, multichannel, 44.1k->48k resampling, i16/u16 clamping) |
| **Ring buffer** | COMPLETE | `src/pipeline/ring_buffer.rs` (4 unit tests covering read/write, wraparound, underrun silence, backpressure) |
| **CPAL output** | COMPLETE | `src/output/stream.rs` (`test_mock_audio_sink_lifecycle`, `test_shared_audio_controls_volume_and_mute`, WASAPI `sonar doctor`) |
| **Playback lifecycle** | COMPLETE | `tests/playback_tests.rs` (WAV, FLAC, OGG, MP3 lifecycle verification) |
| **TUI** | COMPLETE | `src/tui/app.rs` (`test_headless_tui_rendering_with_test_backend`) |
| **Controls** | COMPLETE | `src/tui/app.rs` & `tests/playback_tests.rs` (Play, Pause, Stop, VolumeUp, VolumeDown, ToggleMute, Shutdown) |
| **Visualization** | COMPLETE | `src/visualization/analyzer.rs` (`test_fft_impulse_response`, `test_hann_window_symmetry`, `test_playback_with_spectrum_analysis_tap`) |
| **Regression suite** | COMPLETE | 82/82 tests passing across all unit and integration targets |

---

## 8. Remaining Limitations & Deferred Functionality

* **Track Seeking:** Deferred to S5 (requires sample-accurate Symphonia reader seek integration and ring-buffer flush synchronization).
* **Playlist / Directory Queueing:** Deferred to S5 (S4 focuses on single-file playback via `sonar play <FILE>`).

---

## 9. Final Release Recommendation

Sprint S4 meets all architectural, real-time safety, functional, and verification exit criteria. The repository is recommended for senior sign-off and tagging as release `v-0.0.4`.

```