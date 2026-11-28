# SONAR S5 — Existing Architecture Audit & Codebase Inspection

**Sprint:** S5 — Provider Feasibility & Hybrid Architecture Investigation  
**Phase:** 1 — Minimal Existing Codebase Inspection  
**Audit Target:** Commit `99c54aacdcf1b594de906400286a27939ae97a47` (`tag: v-0.0.4`)  
**Author:** Junior Developer (S5 Engineering Brief)  
**Date:** 2026-11-28  

---

## 1. Executive Summary

This document records the architectural audit of the SONAR codebase as established across Sprints S1–S4. The audit was conducted through direct, verified inspection of the source files, manifests, and test suites without modifying any tracked files.

The existing codebase is a clean, single-crate, zero-networking Rust application with a dedicated audio engine, lock-free ring-buffered PCM pipeline, Symphonia file decoding, CPAL/WASAPI real-time audio rendering, Radix-2 FFT spectrum analysis, and a Ratatui-based terminal user interface.

---

## 2. Actual Repository Structure & Module Inventory

```text
sonar/
├── Cargo.toml # Single crate definition (cpal 0.18, crossterm 0.28, ratatui 0.29, symphonia 0.5)
├── Cargo.lock
├── LICENSE # MIT
├── README.md
├── ROADMAP.md
├── docs/
│ ├── architecture/ # ARCHITECTURE.md
│ ├── decisions/ # ADR-0001 through ADR-0005
│ └── development/ # S1-S4 engineering reports; s5/ working sprint docs
├── src/
│ ├── lib.rs # Library root; exports 9 core modules; version/banner
│ ├── main.rs # Binary entry point; forwards argv to cli::run()
│ ├── audio/ # S2: Audio hardware discovery & config
│ │ ├── config.rs # StreamConfigRange, SampleFormat conversions
│ │ ├── device.rs # DeviceInfo, AudioDevice diagnostics
│ │ ├── host.rs # HostInfo, HostManager, CPAL host init
│ │ └── mod.rs
│ ├── cli/ # S1-S4: Command parsing, execution, composition root
│ │ ├── commands.rs # CliCommand enum, parser, execute_*, exit codes
│ │ └── mod.rs # run() dispatch entry point
│ ├── decoder/ # S3: Audio file decoding via Symphonia
│ │ ├── error.rs # DecoderError application error domain
│ │ ├── format.rs # CodecType, ContainerType enums
│ │ ├── metadata.rs # AudioFileMetadata, TrackInfo, AudioTags
│ │ ├── mod.rs # inspect_file(), open_decoder()
│ │ ├── pcm.rs # PcmFormat, PcmChunk (f32 interleaved)
│ │ ├── source.rs # Format sniffer, magic byte validation
│ │ └── stream.rs # AudioDecoder trait, FileDecoder
│ ├── diagnostics/ # S2: System audio diagnostic reporting
│ │ ├── mod.rs # inspect_audio_system()
│ │ └── report.rs # AudioSystemReport, formatting for doctor/devices
│ ├── output/ # S4.2: Real-time audio rendering & hardware sink
│ │ ├── error.rs # OutputError domain
│ │ ├── mod.rs
│ │ └── stream.rs # AudioSink trait, CpalAudioSink, MockAudioSink, SharedAudioControls
│ ├── pipeline/ # S4.1: Lock-free buffering & PCM adaptation
│ │ ├── adapter.rs # PcmAdapter: mono/stereo/surround mixdown, linear resampler
│ │ ├── mod.rs
│ │ └── ring_buffer.rs # SPSC lock-free ring buffer (AtomicU32 IEEE-754 bit-casts)
│ ├── playback/ # S4.3: Playback lifecycle state machine & workers
│ │ ├── command.rs # PlaybackCommand enum (Load, Play, Pause, Volume, etc.)
│ │ ├── controller.rs # PlaybackController, PlaybackDataSource trait
│ │ ├── mod.rs
│ │ ├── state.rs # PlaybackState machine, PlaybackSnapshot read model
│ │ └── worker.rs # DecoderWorker background thread
│ ├── tui/ # S4.4: Terminal User Interface (Ratatui/Crossterm)
│ │ ├── app.rs # run_app() event loop (~30 FPS), keybindings
│ │ ├── mod.rs
│ │ ├── terminal.rs # TerminalGuard RAII terminal restore
│ │ ├── theme.rs # Color palette & UI styling
│ │ └── view.rs # draw_ui() layout & spectrum widgets
│ └── visualization/ # S4.3: FFT & Spectrum Analysis
│ ├── analyzer.rs # SpectrumAnalyzer worker, SpectrumState (24 bars)
│ ├── fft.rs # In-place Radix-2 Cooley-Tukey FFT, Hann window
│ └── mod.rs
└── tests/ # 82 automated tests (64 unit, 18 integration)
├── decoder_tests.rs # S3 format decoding, CRC corrupted pages, fixtures
├── diagnostics_tests.rs # S2 CLI parsing, device report formatting
├── fixtures/ # Synthesized test WAV/MP3/FLAC/OGG with PROVENANCE.md
└── playback_tests.rs # S4 mock-sink playback lifecycle, volume clamping
```

---

## 3. Module Responsibilities & Boundary Map

| Subsystem / Module | Primary Responsibility | Owns Mutable State? | Key Public Interfaces / Types | Dependencies |
|---|---|---|---|---|
| `audio` | Host & device discovery via CPAL | No (stateless inspection) | `DeviceInfo`, `AudioHost`, `init_default_host` | `cpal` |
| `decoder` | File container sniffing, demuxing & PCM chunk decoding | Yes (in `FileDecoder` stream) | `AudioDecoder`, `FileDecoder`, `PcmChunk`, `PcmFormat`, `inspect_file` | `symphonia`, `std::fs` |
| `diagnostics` | Diagnostic aggregation & formatted reporting | No (reads `audio` diagnostics) | `AudioSystemReport`, `inspect_audio_system` | `audio` |
| `pipeline` | Sample rate/channel adaptation & bounded SPSC buffer | Yes (atomic ring buffer slots) | `PcmAdapter`, `new_spsc_buffer`, `PcmProducer`, `PcmConsumer`, `RingBufferMonitor` | `decoder` (`PcmFormat`, `PcmChunk`) |
| `output` | Real-time CPAL stream management & volume control | Yes (stream handle, atomic controls) | `AudioSink`, `CpalAudioSink`, `MockAudioSink`, `SharedAudioControls` | `cpal`, `audio`, `pipeline` |
| `playback` | Playback state machine, worker lifecycle & coordination | Yes (`PlaybackController` state, worker thread handle) | `PlaybackDataSource`, `PlaybackController`, `PlaybackCommand`, `PlaybackState`, `PlaybackSnapshot` | `decoder`, `pipeline`, `output` |
| `visualization` | Mono FFT computation & smoothed logarithmic spectrum | Yes (in `SpectrumState` mutex) | `SpectrumAnalyzer`, `SpectrumState`, `fft_radix2_in_place` | `std::thread`, `std::sync` |
| `tui` | 30 FPS terminal rendering & keyboard event loop | Yes (terminal state via RAII guard) | `run_app`, `TerminalGuard`, `draw_ui` | `ratatui`, `crossterm`, `playback` (`PlaybackDataSource`), `visualization` |
| `cli` | CLI argument parsing, command dispatch, composition root | No (ephemeral execution) | `CliCommand`, `run()`, `execute_command`, `exit_codes` | `audio`, `decoder`, `diagnostics`, `playback`, `tui`, `visualization` |

---

## 4. Current Architecture & Data Flow Diagram

```mermaid
flowchart TD
    subgraph Presentation ["Presentation Layer (Terminal-first)"]
        CLI["src/cli/commands.rs\nexecute_play() (Composition Root)"]
        TUI["src/tui/app.rs\nrun_app() (~30 FPS Event Loop)"]
        View["src/tui/view.rs\nRatatui Layout & Spectrum Bars"]
    end

    subgraph Coordination ["Playback Orchestration"]
        PDS["<<trait>> PlaybackDataSource\n(snapshot / execute)"]
        PC["src/playback/controller.rs\nPlaybackController State Machine"]
    end

    subgraph AsyncWorkers ["Background Worker Threads"]
        DW["src/playback/worker.rs\nDecoderWorker Thread\n('sonar-decoder-worker')"]
        VA["src/visualization/analyzer.rs\nSpectrumAnalyzer Thread\n('sonar-spectrum-analyzer')"]
    end

    subgraph EngineCore ["Audio Engine & Processing Pipeline"]
        Dec["src/decoder/stream.rs\nFileDecoder (Symphonia)"]
        Adap["src/pipeline/adapter.rs\nPcmAdapter (Resample & Mixdown)"]
        SPSC["src/pipeline/ring_buffer.rs\nBounded SPSC Ring Buffer (250ms)\n(Zero Alloc / Lock-free)"]
        Ctrl["src/output/stream.rs\nSharedAudioControls (AtomicU32/AtomicBool)"]
        Sink["src/output/stream.rs\nCpalAudioSink (WASAPI Output Stream)"]
    end

    subgraph Hardware ["Operating System / Audio Hardware"]
        Device["WASAPI Audio Endpoint (e.g. 48kHz F32 Stereo)"]
    end

    %% Wiring & Control Flow
    CLI -->|spawns| VA
    CLI -->|creates & loads| PC
    CLI -->|hands player to| TUI
    TUI -->|reads state via| PDS
    TUI -->|sends commands via| PDS
    PDS -.->|implemented by| PC
    TUI -->|renders| View

    PC -->|spawns & manages| DW
    PC -->|controls| Sink
    PC -->|updates volume/mute| Ctrl

    %% Sample & Audio Pipeline Data Flow
    DW -->|reads packets| Dec
    Dec -->|PcmChunk| DW
    DW -->|adapts chunk| Adap
    Adap -->|mono tap via try_send| VA
    Adap -->|interleaved f32 samples| SPSC
    VA -->|updates 24 bars| View

    %% Realtime Callback Path (Lock-free & Protected)
    Sink -.->|real-time data callback| SPSC
    Sink -.->|reads effective gain| Ctrl
    Sink -->|renders PCM to| Device

```

---

## 5. Threading Model & Real-Time Isolation

The existing S4 architecture enforces strict four-thread isolation:

* **Main / UI Thread:**
* Runs `run_app()` at ~30 FPS (33ms ticks).
* Reads keyboard input via Crossterm.
* Polls `PlaybackDataSource::snapshot()` and `SpectrumState::get_bars()`.
* Never performs audio decoding, file I/O, or blocking audio operations.


* **Decoder Background Worker (`sonar-decoder-worker`):**
* Spawns in `DecoderWorker::spawn_file()`.
* Reads chunks from Symphonia `FileDecoder`, feeds them to `PcmAdapter`.
* Writes adapted `f32` samples into `PcmProducer`.
* Sleeps 5ms on backpressure when the bounded 250ms ring buffer is full.
* Pushes mono PCM slices to `SpectrumAnalyzer` via non-blocking `SyncSender::try_send()`.
* Safely terminates via atomic flag + channel signal on track stop/drop.


* **Spectrum Analyzer Worker (`sonar-spectrum-analyzer`):**
* Spawns in `SpectrumAnalyzer::spawn()`.
* Receives mono PCM slices from channel (capacity 8).
* Applies Hann window and in-place Radix-2 FFT (1024 points).
* Smooths logarithmic frequency magnitudes across 24 bins with exponential decay into `SpectrumState`.


* **Real-time Audio Callback Thread (CPAL / WASAPI):**
* High-priority OS audio thread invoked by WASAPI engine.
* Invokes `PcmConsumer::read_with_gain_or_silence()` to fill the hardware buffer.
* Reads atomic gain from `SharedAudioControls`.
* **Guarantees verified:** Zero heap allocations, zero mutex locks, zero file I/O, zero network calls, zero decoding logic.



---

## 6. Existing Public Interfaces & Contracts

* **`PlaybackDataSource` Trait (`src/playback/controller.rs`):**
```rust
pub trait PlaybackDataSource: Send {
    fn snapshot(&self) -> PlaybackSnapshot;
    fn execute(&mut self, cmd: PlaybackCommand) -> Result<(), String>;
}

```


Primary UI abstraction seam. Decouples terminal (and future desktop) views from concrete controller implementation.
* **`AudioDecoder` Trait (`src/decoder/stream.rs`):**
```rust
pub trait AudioDecoder {
    fn format(&self) -> &PcmFormat;
    fn metadata(&self) -> &AudioFileMetadata;
    fn total_frames(&self) -> Option<u64>;
    fn next_chunk(&mut self) -> Result<Option<PcmChunk>, DecoderError>;
}

```


Decoder abstraction seam. Any custom audio source (local file, memory buffer, or network stream) implementing this trait can be passed directly to `PlaybackController::load_custom()`.
* **`AudioSink` Trait (`src/output/stream.rs`):**
```rust
pub trait AudioSink: Send {
    fn play(&mut self) -> Result<(), OutputError>;
    fn pause(&mut self) -> Result<(), OutputError>;
    fn output_format(&self) -> &PcmFormat;
    fn device_name(&self) -> &str;
    fn controls(&self) -> &Arc<SharedAudioControls>;
}

```


Hardware output abstraction seam. Decouples playback lifecycle from physical CPAL/WASAPI devices, enabling mock testing in headless environments.

---

## 7. Architectural Observations & Limitations for Hybrid Evolution

* **Composition Root in CLI:**
`execute_play()` in `src/cli/commands.rs` currently instantiates the analyzer, controller, loads the file, and runs the TUI directly. There is no intermediate Application Service layer to coordinate multi-source loading, search, or playlists.
* **Single-Track Focus:**
`PlaybackCommand` only supports loading a single `PathBuf` (`PlaybackCommand::Load(PathBuf)`). It contains no concepts of Track IDs, Queues, Next/Previous tracks, or Online stream URLs.
* **Polling-Based Lifecycle:**
Stream EOF is detected by polling `PlaybackController::update_lifecycle()` against `RingBufferMonitor::is_drained()`. There is no asynchronous event bus (e.g., `Event::TrackEnded`) to notify the application layer when a queue item finishes.
* **Decoder Format Pre-Negotiation:**
`load_file()` inspects file metadata to discover sample rate and channel count before opening the CPAL sink. For live online audio streams, format properties may need to be probed dynamically or normalized by `PcmAdapter`.
* **Absence of Networking / Async Runtime:**
The entire codebase is synchronous and standard-library-first. Introducing an online music provider requires introducing HTTP/TLS/JSON capabilities without allowing async primitives to leak into the audio engine or realtime callback.

---

## 8. Protected Subsystems Inventory (Brief §12.1)

The following modules represent the core audio-engineering foundation and must not be modified during hybrid architecture expansion without a scoped, approved ADR:

* `src/decoder/` (all format sniffers, PCM chunk models, Symphonia file decoders)
* `src/pipeline/` (lock-free SPSC ring buffer, sample-rate resampler, channel adapter)
* `src/output/` (CPAL output sink, WASAPI callback, lock-free `SharedAudioControls`)
* `src/playback/worker.rs` (dedicated background decoding loop)
* `src/visualization/` (Radix-2 FFT and spectrum smoothing math)

---

## 9. Phase 1 Exit Criteria Verification

| Exit Criterion | Status | Evidence |
| --- | --- | --- |
| Actual project structure documented | ✅ Complete | Section 2 |
| Critical S1–S4 modules identified | ✅ Complete | Section 3 |
| Existing playback flow understood | ✅ Complete | Section 4 |
| Existing interfaces documented | ✅ Complete | Section 6 |
| Current architecture diagram created | ✅ Complete | Section 4 (Mermaid) |
| No runtime files modified | ✅ Verified | `git diff --name-only` clean |

```