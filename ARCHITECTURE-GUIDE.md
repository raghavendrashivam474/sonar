# SONAR Architecture — A Guided Tour

SONAR is a Rust audio engine with three presentation surfaces at different maturity levels:

- **CLI** (`sonar devices|doctor|inspect|decode|play`) — implemented
- **Terminal UI** (`ratatui`/`crossterm`) — implemented
- **Flutter desktop app** — prototype implemented through Flutter Rust Bridge v2

The core design is a **layered architecture with a real-time-safe audio pipeline**. The docs describe six subsystems; the current code implements most of the audio engine and application/orchestration parts, while domain models, persistence, providers, and platform integrations are still roadmap work.

---

## 1. The Layered Map

The governing spec is `docs/architecture/ARCHITECTURE.md` and `ADR-0007`.

| Layer | What it owns | Current code |
|---|---|---|
| **Presentation** | CLI, TUI, Flutter UI | `src/cli/`, `src/tui/`, `apps/flutter/` |
| **Application** | Commands, snapshots, orchestration, bridge actor | `src/playback/`, `src/bridge/` |
| **Domain** | Track/queue/playback models | Partly in `src/playback/state.rs` and `src/decoder/metadata.rs`; full domain module is planned S6.1 |
| **Audio Engine** | Decode, adapt, buffer, render, visualize | `src/audio/`, `src/decoder/`, `src/pipeline/`, `src/output/`, `src/visualization/` |
| **Infrastructure** | Filesystem, SQLite, providers | Filesystem via `std::fs`; SQLite/providers planned |
| **Platform** | WASAPI/ALSA/AAudio, MediaSession, AudioFocus | CPAL/WASAPI today; mobile/desktop integration planned |

Dependency direction is strictly downward:

```
Presentation
    │ commands / snapshots
    ▼
Application  ──────────► Infrastructure
    │
    ▼
Domain
    ▲
    │
Audio Engine
    │
    ▼
Platform / OS audio
```

The key rule from `DEPENDENCY-RULES.md`: presentation never touches CPAL streams or ring buffers directly, and the real-time audio callback never allocates, locks, or performs I/O.

---

## 2. End-to-End Playback Flow

For `sonar play song.flac`:

```
main.rs
  └─ cli::run
      └─ CliCommand::Play
          └─ execute_play()
              ├─ SpectrumAnalyzer::spawn()       → analyzer thread + channel
              ├─ PlaybackController::new(0.8)
              ├─ set_analysis_sender(viz_tx)
              ├─ load_file(path)
              └─ play()
                  └─ TUI run_app(controller, spectrum_state)
```

`PlaybackController::load_file` (`src/playback/controller.rs`) does the setup:

1. Probe metadata with `decoder::inspect_file`.
2. Choose the requested `PcmFormat` from the track.
3. Allocate a bounded SPSC ring buffer sized for ~250 ms (`pipeline::ring_buffer`).
4. Open a CPAL output sink, negotiating the device format (`output::stream`).
5. Spawn a decoder worker targeting the sink's actual output format.
6. Move to `PlaybackState::Ready`; `play()` starts the CPAL stream.

### Decoder thread

`DecoderWorker` (`src/playback/worker.rs`) owns the decoder:

```
FileDecoder (Symphonia)
  → next_chunk() → PcmChunk
  → PcmAdapter: channel remix + linear-interpolation resample
  → optional mono tap for visualization
  → PcmProducer::write_samples()
```

If the ring buffer is full, the worker sleeps briefly and retries. This is backpressure on the **decoder thread**, not the audio callback.

### Real-time audio callback

The CPAL callback (`src/output/stream.rs`) does only:

```
PcmConsumer::read_with_gain_or_silence()
  → apply atomic volume/mute gain
  → clamp to [-1.0, 1.0]
  → fill silence on underrun
  → write to hardware buffer
```

For `I16`/`U16` devices it uses a preallocated scratch buffer (`RT_SCRATCH_BUFFER_CAPACITY = 2048`) and chunks the work. No allocation happens inside the callback.

### Lifecycle

`RingBufferMetrics` tracks:

- samples written/read
- underrun count
- backpressure count
- producer EOF

`PlaybackController::update_lifecycle()` transitions to `Completed` when the producer hit EOF and the buffer is drained.

---

## 3. Visualization Flow

```
Decoder worker
  └─ mono downmix chunk
      └─ SyncSender<Vec<f32>> (bounded, capacity 8)
          └─ SpectrumAnalyzer thread
              ├─ 1024-point Hann-windowed FFT
              ├─ 24 logarithmic frequency bins
              ├─ exponential smoothing
              └─ SpectrumState (Arc<Mutex<[f32; 24]>>)
                  ├─ TUI reads at ~30 FPS
                  └─ Flutter reads via bridge/visualizer DTO
```

The visualizer tap is intentionally lossy: if the analyzer channel is full, samples are dropped so audio playback is never blocked.

---

## 4. Threading and Concurrency Model

| Thread | Owner | Communication |
|---|---|---|
| UI / main | TUI or Flutter | Snapshots + commands |
| Decoder worker | `DecoderWorker` | SPSC producer, mpsc stop signal |
| Audio callback | CPAL/OS | SPSC consumer, atomic controls |
| Spectrum analyzer | `SpectrumAnalyzer` | Bounded sync channel + mutex state |
| Bridge actor | `BridgeService` | mpsc request/response channels |

The important boundary is **decoder thread → ring buffer → audio callback**. Volume and mute cross threads through `SharedAudioControls`, which stores `f32` bits in atomics.

`PlaybackDataSource` is the TUI-facing contract:

```rust
fn snapshot(&self) -> PlaybackSnapshot;
fn execute(&mut self, cmd: PlaybackCommand) -> Result<(), String>;
```

That keeps the TUI testable without hardware (`MockAudioSink`, `TestBackend`).

---

## 5. Frontends

### CLI/TUI

`src/cli/commands.rs` parses commands and dispatches them. `sonar play` builds the controller directly on the main thread and hands it to `tui::run_app`.

`src/tui/app.rs` loops at ~30 FPS:

- snapshot → draw
- keyboard → `PlaybackCommand`
- `q`/Esc → `Shutdown`

### Flutter

`src/bridge/` is the FRB boundary:

- `api.rs` — exported functions (`bridge_load_file`, `bridge_play`, etc.)
- `dto.rs` — owned DTOs; **no raw PCM crosses FFI**
- `service.rs` — singleton actor thread that exclusively owns the `PlaybackController`

Flutter calls go through `mpsc` request/response messages. The actor loop also calls `update_lifecycle()` every 20 ms. The Dart side (`apps/flutter/lib/src/services/audio_controller.dart`) polls:

- snapshot at 10 Hz
- visualizer frame at ~30 Hz

This is the correct pattern for a single-owner audio controller, but note that the `#[frb(sync)]` snapshot API blocks the caller on a channel with a 500 ms timeout.

---

## 6. Cargo Feature Gating

From `Cargo.toml`:

| Feature | Enables |
|---|---|
| `cli` | CLI module and binary |
| `tui` | `cli` + `ratatui` + `crossterm` |
| `flutter` | `flutter_rust_bridge` + `src/bridge/` + generated FRB code |
| default | `cli` + `tui` |

The crate builds as both `lib` and `cdylib`:

- `cargo build` → terminal app
- `cargo build --no-default-features` → headless core
- `cargo build --features flutter` → bridge-enabled dynamic library

This is what lets the core compile independently of Flutter or terminal dependencies.

---

## 7. Current Reality vs. Target Architecture

The docs are somewhat ahead of the code. Currently:

**Implemented**

- audio host/device discovery and diagnostics
- WAV/FLAC/MP3/OGG decoding via Symphonia
- PCM adaptation: channel remix + linear resampling
- lock-free SPSC ring buffer
- CPAL real-time playback
- playback state machine and commands
- TUI and spectrum visualization
- FRB bridge and Flutter prototype

**Still specification-only**

- `src/domain/` entities (`Track`, `Album`, `Playlist`, `PlaybackQueue`)
- a dedicated `ApplicationService` / `CommandDispatcher` / `EventBroadcaster`
- SQLite persistence and FTS5 search
- Jamendo / Internet Archive providers
- Android `MediaSession`, `AudioFocus`, foreground service
- Windows SMTC / Linux MPRIS / macOS media keys

Also, `lib.rs` declares `SPRINT_ID = "SONAR-S6.0.3"`, while the README and architecture docs still say S6.0.2 — the code has moved into the bridge sprint after the contract baseline.

---

## 8. Architectural Invariants to Preserve

When changing the code, these are the load-bearing rules:

1. **No allocation, blocking, locking, or I/O in the CPAL callback.**
2. **Only the decoder worker writes to the ring buffer; only the audio callback reads it.**
3. **Presentation talks through commands and snapshots, never engine internals.**
4. **No raw PCM over FFI/JNI.**
5. **The bridge owns exactly one controller instance, on exactly one actor thread.**
6. **DTOs are owned value types; no borrowed engine pointers cross boundaries.**

---

## 9. A Few Sharp Edges Worth Knowing

These aren't necessarily bugs, but they're useful when navigating the code:

- `ring_buffer::create_ring_buffer` is a legacy exported helper. It returns a *detached snapshot* of `RingBufferMetrics` via `metrics_snapshot_handle`, not the live metrics. Production code uses `new_spsc_buffer` and `RingBufferMonitor`.
- `PcmAdapter` and the mono visualization tap allocate/resize `Vec`s per chunk. That's fine on the decoder thread, but it would be forbidden in the callback.
- The TUI path does **not** call `update_lifecycle()`. The bridge actor does. So lifecycle completion is currently driven only by the Flutter/bridge path and by tests that call it explicitly.
- `DTO-SPECIFICATION.md` says 64 visualizer bars; the implementation uses `SPECTRUM_BARS = 24`. The bridge contract also says 24, so the DTO spec is stale.
- `load_file` probes the file once via `inspect_file`, then `DecoderWorker::spawn_file` opens and probes it again. Minor duplication, but harmless.

---

## 10. Best Entry Points for Further Reading

1. `docs/architecture/ARCHITECTURE.md` — high-level map
2. `docs/decisions/ADR-0004-REALTIME-PLAYBACK-ARCHITECTURE.md` — why the ring buffer exists
3. `src/playback/controller.rs` — orchestration center
4. `src/pipeline/ring_buffer.rs` — real-time concurrency contract
5. `src/output/stream.rs` — actual audio callback
6. `src/decoder/mod.rs` + `src/pipeline/adapter.rs` — decode/adapt pipeline
7. `src/bridge/service.rs` — Flutter integration boundary
8. `src/tui/app.rs` + `src/tui/view.rs` — presentation loop
