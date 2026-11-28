# SONAR S6.0.1 — Module Inventory & Responsibility Matrix

**Sprint ID:** S6.0.1  
**Audit Baseline Commit:** `1e284cc6e2c94515597f477f11c7054f00017249` (`v-0.0.5`)  
**Verified Source Scope:** 36 Rust source files across 9 modules + root in `src/` (5,313 LOC) + 3 test files in `tests/` (569 LOC). Total: 39 files, 5,882 LOC.

---

## 1. Verified Module Responsibility Matrix

| Module Path | Files | LOC | Pub Items (Fn / Struct / Enum / Trait) | Primary Responsibility | State Ownership | Threading Model | Test Coverage | Target Role in S6+ |
|---|:---:|:---:|:---:|---|---|---|---|---|
| `src/audio` | 4 | 627 | 12 / 5 / 4 / 0 | OS audio host and device enumeration, supported stream configuration ranges, and device info discovery via CPAL. | Stateless queries (queries OS endpoints on demand). | Main / Caller thread. Non-real-time. | 7 unit tests (host initialization, device listing, range conversion). | **Adapt / Preserve** (Windows WASAPI verified; evaluate AAudio on Android). |
| `src/cli` | 2 | 458 | 4 / 0 / 1 / 0 | CLI argument parsing, execution dispatch, process exit codes, and composition root for terminal player. | Owns parsed CLI flags and command routing state. | Main / Calling process thread. | 8 unit tests + 3 integration tests (`diagnostics_tests.rs`). | **Preserve** (Kept intact for terminal CLI workflows; composition root extracted to app facade). |
| `src/decoder` | 7 | 1,225 | 12 / 7 / 3 / 1 | Audio format probing, metadata tag inspection, container demuxing, and packet-to-PCM decoding via Symphonia. | `FileDecoder` owns open file handle, Symphonia decoder state, and frame offset. | Background worker thread (`DecoderWorker`). | 18 unit tests + 12 integration tests (`tests/decoder_tests.rs`). | **Reuse directly** (Zero platform-specific code; format support shared across all platforms). |
| `src/diagnostics` | 2 | 379 | 4 / 1 / 0 / 0 | Audio subsystem health assessment, device capability inspection, and formatted diagnostic reporting (`sonar doctor`). | Immutable report generation model (`AudioSystemReport`). | Caller thread. | 4 unit tests + 3 integration tests. | **Reuse / Preserve** (Valuable diagnostic tool for Windows and terminal debugging). |
| `src/output` | 3 | 412 | 10 / 3 / 1 / 1 | Output abstraction (`AudioSink`), CPAL stream lifecycle management, hardware config negotiation, atomic volume/mute. | `SharedAudioControls` (atomic), `CpalAudioSink` owns active CPAL output stream. | Real-time OS audio callback thread. Lock-free. | 2 unit tests (`SharedAudioControls`, `MockAudioSink`). | **Adapt** (Windows CPAL stream preserved; implement Android platform sink/adapter). |
| `src/pipeline` | 3 | 866 | 28 / 5 / 0 / 0 | Sample-rate linear interpolation, channel matrix adaptation, sample format conversion, bounded lock-free SPSC buffer. | Lock-free SPSC buffer owns `AtomicU32` ring storage and metrics. `PcmAdapter` owns resample phase. | Cross-thread bridge: written by worker thread, read by real-time callback thread. | 11 unit tests (resampling continuity, channel up/downmix, SPSC underrun/backpressure). | **Preserve & Reuse directly** (Core real-time asset; 100% platform-independent and lock-free). |
| `src/playback` | 5 | 635 | 14 / 3 / 2 / 1 | Playback coordination, transport state machine, worker lifecycle management, UI snapshot generation (`PlaybackDataSource`). | `PlaybackController` owns active worker handle, sink handle, buffer monitor, and current path. | Orchestrates caller thread, worker thread, and callback thread. | 1 unit test + 3 integration tests (`tests/playback_tests.rs`). | **Reuse & Extend** (Preserve single-track transport; bind to future multi-track queue service). |
| `src/tui` | 5 | 360 | 7 / 2 / 0 / 0 | Terminal user interface rendering (Ratatui/Crossterm), 30 FPS tick loop, keyboard event handling, panic-safe terminal restore. | Owns terminal state guard and active render loop state. | Interactive UI thread. Consumes `PlaybackDataSource`. | 1 headless test (`test_headless_tui_rendering_with_test_backend`). | **Preserve** (Feature-gate behind `tui` Cargo feature in future so mobile builds skip Crossterm/Ratatui). |
| `src/visualization`| 3 | 277 | 6 / 2 / 0 / 0 | Radix-2 Cooley-Tukey FFT, Hann windowing, 24 logarithmic frequency bands, lock-free spectrum state sharing. | `SpectrumState` owns 24 `AtomicU32` normalized magnitude values. | Dedicated background analyzer thread fed by non-blocking channel tap. | 3 unit tests (Hann symmetry, impulse response, spectrum rendering). | **Reuse directly** (Zero external dependencies; can drive both TUI and Flutter spectrum widgets). |
| `src (root)` | 2 | 74 | 1 / 0 / 0 / 0 | Root crate exports (`lib.rs`) and binary entry point (`main.rs`). | Top-level metadata and banner. | Process entry point. | 2 unit tests (version check, banner content). | **Preserve** |

---

## 2. Public API Surface Metrics (Block 10 Scan Breakdown)

| Subsystem Module | Total LOC | `pub fn` | `pub struct` | `pub enum` | `pub trait` | Core Contracts Defined |
|---|:---:|:---:|:---:|:---:|:---:|---|
| `src/pipeline` | 866 | 28 | 5 | 0 | 0 | `PcmAdapter`, `new_spsc_buffer`, `PcmProducer`, `PcmConsumer`, `RingBufferMonitor` |
| `src/playback` | 635 | 14 | 3 | 2 | 1 | `PlaybackController`, `PlaybackDataSource` (trait), `PlaybackCommand`, `PlaybackState`, `PlaybackSnapshot` |
| `src/decoder` | 1,225 | 12 | 7 | 3 | 1 | `AudioDecoder` (trait), `FileDecoder`, `PcmFormat`, `PcmChunk`, `AudioFileMetadata`, `inspect_file` |
| `src/audio` | 627 | 12 | 5 | 4 | 0 | `init_default_host`, `get_default_output_device`, `DeviceInfo`, `AudioHostInfo` |
| `src/output` | 412 | 10 | 3 | 1 | 1 | `AudioSink` (trait), `CpalAudioSink`, `MockAudioSink`, `SharedAudioControls` |
| `src/tui` | 360 | 7 | 2 | 0 | 0 | `run_app`, `TerminalGuard`, `draw_ui` |
| `src/visualization`| 277 | 6 | 2 | 0 | 0 | `SpectrumAnalyzer`, `SpectrumState` |
| `src/cli` | 458 | 4 | 0 | 1 | 0 | `run`, `execute_command`, `CliCommand`, `exit_codes` |
| `src/diagnostics` | 379 | 4 | 1 | 0 | 0 | `inspect_audio_system`, `AudioSystemReport` |
| Root (`lib.rs`, `main.rs`) | 74 | 1 | 0 | 0 | 0 | `banner`, `SPRINT_ID`, `VERSION` |
| **TOTAL** | **5,313** | **98** | **28** | **11** | **3** | **Key Abstraction Points: 3 traits (`AudioDecoder`, `AudioSink`, `PlaybackDataSource`)** |

---

## 3. Structural Isolation & Coupling Analysis

1. **Zero External Trait Leaks in Engine Core:**  
   The audio pipeline (`src/pipeline/`), decoder (`src/decoder/`), and playback coordinator (`src/playback/`) expose pure application types (`PcmFormat`, `PcmChunk`, `PlaybackSnapshot`). CPAL types are strictly isolated inside `src/audio/` and `src/output/`.
2. **Terminal UI Decoupled via `PlaybackDataSource`:**  
   `src/tui/app.rs` binds strictly to the `PlaybackDataSource` trait. It has zero coupling to CPAL or file decoding internals.
3. **Absence of Domain & Persistence Layers:**  
   Currently, there are no domain entities representing multi-track queues, playlists, track catalogues, or database persistence. The engine operates exclusively in single-file ephemeral playback mode.