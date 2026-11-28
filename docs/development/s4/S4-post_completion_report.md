# SONAR — Post-Sprint S4 Engineering Handoff & Final Verification Report

**To:** Senior Developer / Project Lead  
**From:** Incoming Developer — S4 Continuation & Recovery Assignment  
**Project:** SONAR  
**Sprint:** S4 — Realtime Playback & Terminal Experience (`FIRST SOUND`)  
**Repository:** `https://github.com/raghavendrashivam474/sonar.git`  
**Branch:** `feature/s4-realtime-playback`  
**Baseline HEAD at Takeover:** `88ad4c7` (Tag: `v-0.0.3` — `docs(s3): add engineering reports and update project readme for s3`)  
**Target Release:** `v-0.0.4`  
**Platform:** Windows 10/11 x64 (`WASAPI` via `CPAL 0.18.2`)  
**Report Status:** Complete — Submitted for Senior Developer Review and Sign-Off  

---

## 1. Executive Summary

I took over the SONAR S4 (`FIRST SOUND`) assignment at a point where the repository failed to compile due to three compiler errors in `src/cli/commands.rs`, blocking Clippy, the test suite, and release builds.

Following your handoff instructions, I did **not** assume the repository contained only the broken CLI edit, nor did I reset or discard any working-tree state. Instead, I performed a non-destructive forensic audit of the working tree and discovered a major finding:

1. **The previous developer had already implemented the core S4 subsystems as untracked modules** (`src/pipeline/`, `src/output/`, `src/playback/`, `src/tui/`, `src/visualization/`) along with architectural decision records (`ADR-0004`, `ADR-0005`) and `Cargo.toml` dependencies (`ratatui = "0.29"`, `crossterm = "0.28"`).
2. **The compilation failure occurred at the very last integration step** when the previous developer attempted to wire `sonar play <FILE>` into `src/cli/commands.rs` using an incompatible iterator pattern and an undeclared `CliCommand::Play` enum variant, leaving the CLI entry point broken and the playback engine disconnected from `main.rs`.
3. **The S3 MP3 test fixture (`tests/fixtures/sample.mp3`) was still a silent stub** (`1,152` frames, `Peak: 0.0000`, `RMS: -inf dBFS`), and there was no dedicated multi-format integration test suite verifying the full S4 playback + spectrum analysis pipeline end-to-end.

I recovered and preserved all valid S4 subsystem work, repaired `src/cli/commands.rs` to cleanly parse and dispatch `sonar play <FILE>` into the real playback controller and TUI loop, regenerated a deterministic audible MP3 fixture (`11,025` frames, `Peak: 0.6338`, `RMS: -9.03 dBFS`), authored a new hardware-independent integration suite (`tests/playback_tests.rs`), and reorganized `docs/development/` into clean per-sprint directories (`s1/`, `s2/`, `s3/`, `s4/`).

**Final Verification State:**
- **Tests:** **82/82 passing** across all targets (up from 62/62 at S3 closure; +20 new S4 unit and integration tests).
- **Formatting:** `cargo fmt --all -- --check` passes with 0 diffs.
- **Static Analysis:** `cargo clippy --all-targets --all-features -- -D warnings` passes with 0 warnings and 0 errors.
- **Release Binary:** `cargo build --release` succeeds cleanly.
- **Hardware Diagnostics & Decode:** Verified against live Windows WASAPI devices (`Realtek(R) Audio`) and all four audio formats (WAV, FLAC, OGG/Vorbis, MP3).

---

## 2. Handoff Recovery & Forensic Repository Audit

Before modifying a single line of code, I inspected the Git state on `feature/s4-realtime-playback`.

### 2.1 What Was Found in the Working Tree
- **Base Commit:** `88ad4c7` (`v-0.0.3`), clean ancestor with no rewritten history.
- **Modified Tracked Files (4):**
  - `Cargo.toml` & `Cargo.lock`: Added `crossterm = "0.28"` and `ratatui = "0.29"`.
  - `src/lib.rs`: Exported `pub mod output`, `pipeline`, `playback`, `tui`, and `visualization`; updated `SPRINT_ID` to `"SONAR-S4"`.
  - `src/cli/commands.rs`: Contained an incomplete, non-compiling `"play"` match arm at lines 72–80.
- **Untracked S4 Subsystem Files (19 source files + 5 docs):**
  - `src/pipeline/` (`mod.rs`, `adapter.rs`, `ring_buffer.rs`)
  - `src/output/` (`mod.rs`, `error.rs`, `stream.rs`)
  - `src/playback/` (`mod.rs`, `command.rs`, `state.rs`, `worker.rs`, `controller.rs`)
  - `src/tui/` (`mod.rs`, `theme.rs`, `terminal.rs`, `view.rs`, `app.rs`)
  - `src/visualization/` (`mod.rs`, `fft.rs`, `analyzer.rs`)
  - `docs/decisions/ADR-0004-REALTIME-PLAYBACK-ARCHITECTURE.md`
  - `docs/decisions/ADR-0005-TERMINAL-UI-ARCHITECTURE.md`
  - `docs/development/S4-ARCHITECTURE.md`, `S4-IMPLEMENTATION-PLAN.md`, `S4-INITIAL-REPOSITORY-AUDIT.md`

Auditing those untracked modules revealed that they were well-structured, adhered to the S4 architecture brief, and already contained internal unit tests—they were simply prevented from compiling and executing by the syntax/type errors in `src/cli/commands.rs`.

---

## 3. What Was Implemented & How It Works

### 3.1 Real-Time Audio Pipeline (`src/pipeline/`)
- **Producer-Side PCM Adaptation (`src/pipeline/adapter.rs`):**
  - `PcmAdapter` converts decoded `PcmChunk`s from the source track's `PcmFormat` (`sample_rate`, `channels`) into the active output device's negotiated `PcmFormat` on the **decoder worker thread**—before samples ever enter the ring buffer.
  - Handles channel adaptation:
    - Mono $\rightarrow$ Stereo: Duplicates mono sample across L and R (`[m, m]`).
    - Stereo $\rightarrow$ Mono: Averages L and R (`0.5 * (l + r)`).
    - Multichannel ($>2$) $\rightarrow$ Stereo: Folds channels evenly by parity (`ch % 2 == 0` to Left, `ch % 2 == 1` to Right) and normalizes by channel count so surround tracks never drop channels or clip.
  - Handles sample-rate mismatches (e.g., `44,100 Hz` track on a `48,000 Hz` WASAPI shared-mode device) via stateful linear interpolation that preserves fractional phase continuity and the last frame across chunk boundaries.
  - Provides clamped sample conversion helpers (`f32_to_i16`, `f32_to_u16`) restricting samples to $[-1.0, 1.0]$.
- **Wait-Free Bounded SPSC Ring Buffer (`src/pipeline/ring_buffer.rs`):**
  - Implemented in 100% safe Rust (`zero unsafe blocks`) using a fixed pre-allocated `Box<[AtomicU32]>` storing IEEE-754 `f32::to_bits()` / `f32::from_bits()`.
  - Uses monotonically increasing `write_pos: AtomicUsize` and `read_pos: AtomicUsize` with `Acquire`/`Release` memory ordering, eliminating wraparound ambiguity between empty and full states (`available_read = write_pos.wrapping_sub(read_pos)`).
  - Sized via `capacity_for_duration(sample_rate, channels, 250)` (~250 ms capacity, e.g., 24,000 samples at 48 kHz stereo).
  - **Producer (`PcmProducer`):** Never overwrites unread samples; if `available_write() < input.len()`, it writes only up to capacity and increments `backpressure_count`.
  - **Consumer (`PcmConsumer`):** Reads available samples; if an underrun occurs (`available < out.len()`), it fills the remainder of `out` with `0.0` (silence) and increments `underrun_count`.

### 3.2 Real-Time CPAL/WASAPI Output Engine (`src/output/`)
- **Hardware-Independent Abstraction (`AudioSink` trait in `src/output/stream.rs`):**
  - Defines `play()`, `pause()`, `output_format()`, and `device_name()`, allowing `PlaybackController` to operate identically against `CpalAudioSink` (production WASAPI) or `MockAudioSink` (CI/headless testing).
- **Atomic Audio Controls (`SharedAudioControls`):**
  - Stores volume in `AtomicU32` (`f32::to_bits()`, clamped to `0.0..=1.0`) and mute state in `AtomicBool`, shared via `Arc` between `PlaybackController` and the real-time CPAL callback without locks.
- **Stream Negotiation & Real-Time Callback (`CpalAudioSink`):**
  - Reuses S2's `init_default_host()` to acquire the default WASAPI output device, queries `supported_output_configs()`, and selects an exact rate/channel match or falls back to `default_output_config()`.
  - Supports `SampleFormat::F32`, `SampleFormat::I16`, and `SampleFormat::U16`.
  - **Callback Safety Contract:** Inside `build_output_stream`, the closure reads from `PcmConsumer` into a pre-allocated scratch buffer (`Vec<f32>` allocated *once* before stream creation and captured by move), multiplies each sample by `effective_gain()` (`0.0` if muted, else `volume`), clamps to $[-1.0, 1.0]$, and writes to the CPAL output slice. It performs **zero heap allocations, zero locks, zero file I/O, zero decoding, and zero FFT calculations**.

### 3.3 Playback Orchestration & Worker Lifecycle (`src/playback/`)
- **Background Decoder Worker (`src/playback/worker.rs`):**
  - Spawns a dedicated thread (`sonar-decoder-worker`) owning `Box<dyn AudioDecoder + Send>`.
  - Incrementally calls `decoder.next_chunk()`.
  - If a visualization sender (`SyncSender<Vec<f32>>`) is attached, downmixes the chunk to mono and performs a non-blocking `try_send` (silently dropping visualization frames if the UI/analyzer channel is full).
  - Adapts PCM via `PcmAdapter` and loops until all adapted samples are pushed into `PcmProducer`, sleeping `2 ms` when the ring buffer exerts backpressure.
  - On `Ok(None)` from `decoder.next_chunk()`, calls `producer.mark_eof()` (`producer_eof = true`).
  - Supports clean early termination via `stop_flag: Arc<AtomicBool>` and joins the worker thread in `DecoderWorker::stop()` / `Drop`.
- **Playback Controller (`src/playback/controller.rs`):**
  - Manages the state machine (`Empty`, `Loading`, `Ready`, `Playing`, `Paused`, `Stopped`, `Completed`, `Failed(String)`).
  - Computes real-time elapsed playback duration directly from `monitor.metrics().total_samples_read() / channels / sample_rate` so progress reflects actual samples consumed by the audio device.
  - Implements `PlaybackDataSource` (`snapshot()` and `execute(PlaybackCommand)`) to decouple the playback engine from the TUI.

### 3.4 Terminal User Interface (`src/tui/`)
- **RAII Terminal Restoration Guard (`src/tui/terminal.rs`):**
  - `TerminalGuard::init()` enables `crossterm` raw mode, switches to `EnterAlternateScreen`, and installs a panic hook before returning the `Terminal`.
  - Both `Drop` and the panic hook execute `disable_raw_mode()` and `LeaveAlternateScreen`, guaranteeing the Windows terminal is never left corrupted.
- **Visual Identity & Layout (`src/tui/theme.rs`, `src/tui/view.rs`):**
  - Uses a restrained dark slate/cyan/emerald palette (`ACCENT: RGB(0, 220, 180)`, `SECONDARY: RGB(80, 200, 120)`).
  - Renders three vertical sections:
    1. **Header:** SONAR ASCII block banner.
    2. **Now Playing Panel:** Track Title/Artist/Album tags, technical stream format (`Codec | Sample Rate | Layout | Bit Depth`), 24-bar Unicode frequency spectrum, progress `Gauge` (`MM:SS / MM:SS`), and status/volume/device readout (`[ PLAYING ] Volume: 80% | Device: Headphones (Realtek(R) Audio)`).
    3. **Footer:** Keyboard shortcut bar (`SPACE Play/Pause | S Stop | +/- Volume | M Mute | Q Quit`) plus live underrun indicator if `underruns > 0`.
- **Interactive Event Loop (`src/tui/app.rs`):**
  - Runs at ~30 FPS (`33 ms` poll timeout), drawing `player.snapshot()` and `spectrum` on each tick and dispatching `KeyEventKind::Press` events (`Space`, `s`/`S`, `+`/`=`/`Up`, `-`/`_`/`Down`, `m`/`M`, `q`/`Esc`) into `PlaybackCommand`s.

### 3.5 Live Spectrum Visualization (`src/visualization/`)
- **In-Crate Radix-2 Cooley-Tukey FFT (`src/visualization/fft.rs`):**
  - Zero-dependency, in-place bit-reversal and butterfly FFT (`fft_radix2_in_place`) paired with a precomputed symmetric Hann window (`make_hann_window(1024)`).
- **Spectrum Analyzer Worker (`src/visualization/analyzer.rs`):**
  - Runs on a dedicated background thread (`sonar-spectrum-analyzer`) receiving mono PCM chunks over a bounded `sync_channel(8)`.
  - Maintains a sliding 1024-sample window, applies the Hann window, executes the 1024-point FFT, and maps the 512 positive frequency bins quadratically/logarithmically into `SPECTRUM_BARS = 24` bars.
  - Applies instant attack (`raw > smoothed[i]`) and exponential decay (`smoothed[i] * 0.7 + raw * 0.3`) before updating `SpectrumState` (`Arc<Mutex<[f32; 24]>>`) for Unicode bar rendering (`[' ', ' ', '▂', '▃', '▄', '▅', '▆', '▇']`).

### 3.6 CLI Integration (`src/cli/commands.rs`)
- Added `CliCommand::Play { file_path: String }`, `exit_codes::FATAL_TUI_ERROR = 4`, help documentation, and `execute_play(&file_path)`, which connects `SpectrumAnalyzer`, `PlaybackController`, and `tui::run_app`.

---

## 4. Technical Problems Encountered & How We Mitigated Them

### Problem 1: Three Blocking Compiler Errors in `src/cli/commands.rs`
- **Root Cause:**
  1. `error[E0433]: cannot find type PathBuf in this scope` at line 78 (`file_path: PathBuf::from(file)`).
  2. `error[E0599]: no method named next found for type parameter I` at line 73 (`let file = args.next()`). Not only is `I: IntoIterator` not an `Iterator`, `args` had **already been moved and collected** into `let items: Vec<String> = args.into_iter()...collect()` on line 46. Even if `.into_iter()` had been called, `args` was already consumed.
  3. `error[E0599]: no variant named Play found for enum CliCommand` at line 77, plus no corresponding arm in `execute_command(cmd)`.
- **Mitigation:**
  - Inspected `CliCommand::Inspect` and `CliCommand::Decode` in `src/cli/commands.rs`, which both store `file_path: String` and validate `if items.len() < 2 || items[1].trim().is_empty()`.
  - Added `Play { file_path: String }` to `CliCommand` for consistency across all file-taking CLI commands.
  - Replaced the broken `args.next()` block with bounds-checked indexing on `items`:
    ```rust
    "play" => {
        if items.len() < 2 || items[1].trim().is_empty() {
            return Err(
                "Error: 'play' requires a file path.\nUsage: sonar play <FILE>".into(),
            );
        }
        Ok(Self::Play {
            file_path: items[1].clone(),
        })
    }
    ```
  - Implemented `execute_play(file_path: &str) -> i32` to instantiate `SpectrumAnalyzer::spawn()`, `PlaybackController::new(0.8)`, wire the analysis tap, load the file (returning `FATAL_DECODER_ERROR` on failure), start playback (returning `FATAL_AUDIO_ERROR` on failure), and launch `run_app` (returning `FATAL_TUI_ERROR` on failure).
  - Added `test_parse_play_valid_and_missing_arg` to `src/cli/commands.rs`.

### Problem 2: Silent S3 MP3 Test Fixture (`tests/fixtures/sample.mp3`)
- **Root Cause:** Running `cargo run -- decode tests/fixtures/sample.mp3` revealed that while `sample.wav`, `sample.flac`, and `sample.ogg` contained a 0.25-second 440 Hz stereo tone (`11,025` frames, `RMS: -9.03 dBFS`), `sample.mp3` was a 1-chunk (`1,152` frame) silent stub (`Peak Amplitude: 0.0000`, `RMS Level: -inf dBFS`). Additionally, `tests/fixtures/generate_fixtures.py` only generated WAV, FLAC, and OGG.
- **Mitigation:**
  - Verified that the local Python environment included `soundfile 0.14.0` (`libsndfile` with native MPEG-1 Layer III encoding support).
  - Updated `tests/fixtures/generate_fixtures.py` to encode the exact same deterministic 0.25-second 440 Hz stereo signal (`Left: 0.5 * sin`, `Right: 0.5 * cos`) into `tests/fixtures/sample.mp3`.
  - Verified the new `sample.mp3` (`3,804 bytes`) via `sonar inspect` and `sonar decode`: **11,025 decoded frames, 11 chunks, 0.25 seconds, Peak Amplitude `0.6338`, RMS Level `-9.03 dBFS`**.
  - Updated `tests/fixtures/PROVENANCE.md` to record its reproducible generation provenance.

### Problem 3: Trait Scope & Boxing Errors in New Integration Suite (`tests/playback_tests.rs`)
- **Root Cause:** When writing `tests/playback_tests.rs` to test end-to-end multi-format playback across WAV, FLAC, OGG, and MP3 with `MockAudioSink`, compilation initially failed with:
  - `error[E0599]: no method named format found for struct FileDecoder` (because `format()` is a trait method on `sonar::decoder::AudioDecoder`, which was not imported into scope).
  - `error[E0308]: mismatched types` on `controller.load_custom(decoder, sink)` (expected `Box<dyn AudioDecoder + Send>`, found concrete `FileDecoder`).
  - A `rustfmt` line-wrapping diff on chained `.execute(...).unwrap()` calls.
- **Mitigation:**
  - Imported `sonar::decoder::AudioDecoder` into `tests/playback_tests.rs`, wrapped `Box::new(decoder)` when calling `controller.load_custom(...)`, removed the unused `PcmFormat` import, and ran `cargo fmt --all`.

### Problem 4: OGG/Vorbis Frame Count vs. Authoritative EOF Handling
- **Root Cause:** As discovered in S3, `sample.ogg` has a nominal metadata frame count of `11,025` frames (`0.25s`), but Symphonia's Vorbis decoder legitimately produces `11,840` frames (`0.27s`). Any playback lifecycle check relying on `total_frames` or `duration_seconds` to stop playback would cut off Vorbis streams early.
- **Mitigation:**
  - Verified that `DecoderWorker` ignores metadata frame counts for termination and strictly loops until `decoder.next_chunk()` returns `Ok(None)`, at which point it sets `producer.mark_eof()`.
  - Verified that `PlaybackController::update_lifecycle()` transitions to `PlaybackState::Completed` exclusively when `monitor.metrics().is_drained()` returns `true` (`producer_eof && available_read() == 0`).

### Problem 5: Documentation Directory Clutter
- **Root Cause:** Engineering reports, post-completion reports, audits, and fixture reports from S1, S2, S3, and S4 were all accumulating in a single flat `docs/development/` directory.
- **Mitigation:**
  - Created `docs/development/s1/`, `docs/development/s2/`, `docs/development/s3/`, and `docs/development/s4/`.
  - Used `git mv` for all tracked S1–S3 reports so Git tracks them as clean renames (`R`) with 100% history preservation.
  - Placed all S4 engineering, architecture, audit, current-state, and post-completion reports in `docs/development/s4/` and updated the links in `README.md`.

---

## 5. Preservation of S1–S3 Contracts

All constraints specified in Section 10 of the handoff brief were strictly upheld:
1. **Zero Symphonia Type Leakage:** Symphonia remains completely encapsulated inside `src/decoder/`. All S4 modules (`pipeline`, `output`, `playback`, `tui`, `visualization`) interact strictly with SONAR-owned types (`AudioDecoder`, `AudioFileMetadata`, `PcmChunk`, `PcmFormat`, `DecoderError`).
2. **Incremental Decoding:** `DecoderWorker` consumes audio strictly chunk-by-chunk via `AudioDecoder::next_chunk()` without pre-decoding whole files into memory.
3. **S1–S3 CLI Backwards Compatibility:** `sonar devices`, `sonar devices --verbose`, `sonar doctor`, `sonar inspect <FILE>`, `sonar decode <FILE>`, `sonar --help`, and `sonar --version` remain 100% intact and verified.

---

## 6. Verification & Hardware Evidence

### 6.1 Automated Quality Gates
Executed on Windows 11 x64:

| Check | Command | Status | Details |
|---|---|---|---|
| **Formatting** | `cargo fmt --all -- --check` | **PASS** | 0 formatting diffs |
| **Clippy Lints** | `cargo clippy --all-targets --all-features -- -D warnings` | **PASS** | 0 warnings, 0 errors |
| **Unit Tests (`lib`)** | `cargo test --lib` | **PASS** | 63/63 passed |
| **Unit Tests (`bin`)** | `cargo test --bin sonar` | **PASS** | 1/1 passed |
| **Decoder Integration** | `cargo test --test decoder_tests` | **PASS** | 12/12 passed |
| **Diagnostics Integration** | `cargo test --test diagnostics_tests` | **PASS** | 3/3 passed |
| **Playback Integration** | `cargo test --test playback_tests` | **PASS** | 3/3 passed |
| **Total Test Suite** | `cargo test --all-targets` | **PASS** | **82/82 passed** |
| **Release Build** | `cargo build --release` | **PASS** | Optimized `sonar.exe` produced |

### 6.2 Windows Hardware & Multi-Format Verification
Verified on the local Windows x64 machine using the release binary:
- **WASAPI Host & Device Discovery (`sonar devices` & `sonar doctor`):**
  - Host: `WASAPI` (`AVAILABLE`)
  - Device `[0]`: `Speakers (Realtek(R) Audio)`
  - Device `[1]`: `Headphones (Realtek(R) Audio)` (`Default: YES`, `48000 Hz`, `2 channels`, `F32`, range `8000 - 384000 Hz`, `0 warnings`)
- **Multi-Format Fixture Decode Verification (`sonar decode`):**
  - `tests/fixtures/sample.wav` — `PCM`, `44100 Hz`, `2 ch`, `11025 frames`, `10 chunks`, `0.25s`, `Peak: 0.5000`, `RMS: -9.03 dBFS`
  - `tests/fixtures/sample.flac` — `FLAC`, `44100 Hz`, `2 ch`, `11025 frames`, `3 chunks`, `0.25s`, `Peak: 0.5000`, `RMS: -9.03 dBFS`
  - `tests/fixtures/sample.ogg` — `Vorbis`, `44100 Hz`, `2 ch`, `11840 frames`, `12 chunks`, `0.27s`, `Peak: 0.5117`, `RMS: -9.26 dBFS`
  - `tests/fixtures/sample.mp3` — `MP3`, `44100 Hz`, `2 ch`, `11025 frames`, `11 chunks`, `0.25s`, `Peak: 0.6338`, `RMS: -9.03 dBFS`

---

## 7. Required Component Verification Status Table

| Component | Status | Verification Evidence |
|---|---|---|
| **CLI Play** | **COMPLETE** | `src/cli/commands.rs`: `CliCommand::Play` enum, parser validation, `execute_play` dispatch, `test_parse_play_valid_and_missing_arg`, `sonar --help` output verified. |
| **Playback controller** | **COMPLETE** | `src/playback/controller.rs`: `PlaybackController` & `PlaybackDataSource` implementation; verified by `test_controller_lifecycle_with_mock_sink` and `tests/playback_tests.rs`. |
| **Decoder worker** | **COMPLETE** | `src/playback/worker.rs`: `DecoderWorker` background thread with SPSC backpressure and EOF signaling; verified across WAV, FLAC, OGG, and MP3 in `test_multiformat_playback_lifecycle_with_mock_sink`. |
| **PCM adapter** | **COMPLETE** | `src/pipeline/adapter.rs`: 5 unit tests passing (`test_mono_to_stereo_adaptation`, `test_stereo_to_mono_adaptation`, `test_multichannel_to_stereo_preserves_all_channels`, `test_sample_rate_resampling_44100_to_48000_continuity`, `test_sample_format_conversions_and_clamping`). |
| **Ring buffer** | **COMPLETE** | `src/pipeline/ring_buffer.rs`: Wait-free `AtomicU32` SPSC buffer; 4 unit tests passing (`test_spsc_basic_write_and_read`, `test_spsc_wraparound_integrity`, `test_spsc_underrun_fills_silence_and_increments_counter`, `test_spsc_never_overwrites_unread_samples_and_records_backpressure`). |
| **CPAL output** | **COMPLETE** | `src/output/stream.rs`: `CpalAudioSink`, `MockAudioSink`, and `SharedAudioControls`; verified by `test_mock_audio_sink_lifecycle`, `test_shared_audio_controls_volume_and_mute`, and live Windows WASAPI `sonar doctor` inspection. |
| **Playback lifecycle** | **COMPLETE** | `tests/playback_tests.rs`: `test_multiformat_playback_lifecycle_with_mock_sink` verifying `Ready -> Playing -> Paused -> Playing -> Stopped` across all 4 codecs. |
| **TUI** | **COMPLETE** | `src/tui/`: `Theme`, `TerminalGuard`, `draw_ui`; verified headlessly via `ratatui::backend::TestBackend` in `test_headless_tui_rendering_with_test_backend`. |
| **Controls** | **COMPLETE** | `src/tui/app.rs` & `tests/playback_tests.rs`: Keyboard mapping (`Space`, `S`, `+/-`, `M`, `Q`/`Esc`) and command execution (`Play`, `Pause`, `Stop`, `VolumeUp`, `VolumeDown`, `ToggleMute`, `SetVolume` clamping, `Shutdown`). |
| **Visualization** | **COMPLETE** | `src/visualization/`: Radix-2 FFT & 24-bar `SpectrumAnalyzer`; verified by `test_hann_window_symmetry`, `test_fft_impulse_response`, `test_spectrum_state_rendering`, and `test_playback_with_spectrum_analysis_tap`. |
| **Regression suite** | **COMPLETE** | `cargo test --all-targets`: 82/82 tests passing (all 62 S1–S3 tests + 20 S4 unit/integration tests). |

---

## 8. Repository State & Documentation Deliverables

All changes remain cleanly isolated on branch `feature/s4-realtime-playback`. In accordance with Section 13 of the handoff brief, no history was rewritten and no release tag (`v-0.0.4`) was created prematurely.

### Documentation Deliverables Completed
- `docs/decisions/ADR-0004-REALTIME-PLAYBACK-ARCHITECTURE.md`
- `docs/decisions/ADR-0005-TERMINAL-UI-ARCHITECTURE.md`
- `docs/development/s4/S4-INITIAL-REPOSITORY-AUDIT.md`
- `docs/development/s4/S4-ARCHITECTURE.md`
- `docs/development/s4/S4-IMPLEMENTATION-PLAN.md`
- `docs/development/s4/S4-CURRENT-STATE-REPORT.md`
- `docs/development/s4/S4-ENGINEERING-REPORT.md`
- `docs/development/s4/S4-post_completion_report.md`
- `README.md` (updated with S4 capabilities, `sonar play <FILE>`, keyboard controls, and sprint subfolder links)

---

## 9. Remaining Limitations & Recommendation for Sign-Off

- **Track Seeking:** Sample-accurate forward/backward seeking is deferred to S5 (requires coordinating Symphonia reader packet seeking with atomic SPSC ring-buffer flushing).
- **Playlist / Queue Management:** S4 focuses on single-track playback (`sonar play <FILE>`); directory browsing and multi-track queuing are deferred to S5.

**Recommendation:**  
SONAR S4 (`FIRST SOUND`) satisfies every functional, architectural, real-time safety, and verification requirement in the continuation brief. I request your review and authorization to stage, commit, merge `feature/s4-realtime-playback` to `main`, and tag release **`v-0.0.4`**.