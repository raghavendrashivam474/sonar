# WP02: Bridge API Design & Implementation Report

**Sprint**: SONAR-S6.0.3  
**Work Package**: WP02 — Rust Bridge API  
**Status**: Completed  
**Author**: Engine & Integration Team  
**Date**: March 2025  

---

## 1. Architectural Objective

The goal of WP02 is to expose the core SONAR audio engine capabilities to Flutter through a safe, performant, and thread-decoupled Foreign Function Interface (FFI) boundary, strictly adhering to:
- `docs/architecture/contracts/APPLICATION-CONTRACT.md`
- `docs/architecture/contracts/BRIDGE-CONTRACT.md`
- Real-time audio safety invariants (Zero Raw PCM over FFI, real-time audio callback purity).

---

## 2. Bridge Architecture & Actor Pattern

### 2.1 Single Engine Instance Ownership (`BridgeService`)

Per architectural mandate AC-10, the bridge layer maintains exactly **one** canonical `PlaybackController` instance. To enforce this, `BridgeService` implements an actor-like singleton pattern inside `src/bridge/service.rs`:

```rust
pub struct BridgeService {
    controller: PlaybackController,
    analyzer: SpectrumAnalyzer,
}

static BRIDGE_INSTANCE: OnceLock<Arc<Mutex<Option<BridgeService>>>> = OnceLock::new();

```

* **Thread-Safe Access:** Any Dart thread invoking bridge functions accesses the coordinator via `BridgeService::get_or_init()`.
* **Resource Ownership:** `BridgeService` exclusively owns the `PlaybackController` and a dedicated `SpectrumAnalyzer`.
* **Lifecycle Management:** If the CPAL audio stream fails or device is unplugged, error states are captured and converted into friendly strings or snapshot error statuses without panicking across FFI.

### 2.2 Public Bridge API Functions (`src/bridge/api.rs`)

| FRB API Function | Signature | FRB Mode | Purpose |
| --- | --- | --- | --- |
| `bridge_version()` | `() -> String` | `#[frb(sync)]` | Returns SONAR banner & FRB version |
| `bridge_init()` | `() -> Result<bool, String>` | `#[frb(sync)]` | Initializes coordinator singleton |
| `bridge_load_file(path)` | `(String) -> Result<PlaybackSnapshotDto, String>` | Async | Loads audio file, returns metadata snapshot |
| `bridge_play()` | `() -> Result<(), String>` | Async | Issues `PlaybackCommand::Play` |
| `bridge_pause()` | `() -> Result<(), String>` | Async | Issues `PlaybackCommand::Pause` |
| `bridge_toggle_play_pause()` | `() -> Result<(), String>` | Async | Toggles play/pause |
| `bridge_stop()` | `() -> Result<(), String>` | Async | Issues `PlaybackCommand::Stop` |
| `bridge_set_volume(volume)` | `(f32) -> Result<(), String>` | Async | Clamps volume `0.0..=1.0` and applies |
| `bridge_toggle_mute()` | `() -> Result<(), String>` | Async | Toggles output mute |
| `bridge_get_snapshot()` | `() -> PlaybackSnapshotDto` | `#[frb(sync)]` | Non-blocking telemetry query |
| `bridge_get_visualizer_frame()` | `() -> VisualizerFrameDto` | `#[frb(sync)]` | Non-blocking 24-bin spectrum query |
| `bridge_shutdown()` | `() -> Result<(), String>` | Async | Stops playback, releases stream and device |

---

## 3. Real-Time Audio Callback Purity & Safety Invariants

### 3.1 Audio Callback Isolation

The existing CPAL real-time audio callback in `src/output/stream.rs` runs on a high-priority OS audio thread:

* **Zero Allocations:** No heap allocations occur inside the render loop.
* **Zero Blocking:** The callback communicates with the pipeline strictly via lock-free SPSC ring buffers (`RingBufferReader`).
* **Zero FFI / Zero Flutter Calls:** Flutter and FRB run on separate UI and worker threads. No FFI code, no Dart runtime calls, and no mutex synchronization are ever invoked inside the CPAL callback.

### 3.2 Zero Raw PCM over FFI

In accordance with AC-02, raw decoded PCM samples never cross the FFI boundary:

* Audio samples are decoded in Rust (`src/decoder/`), piped through the ring buffer (`src/pipeline/`), and rendered directly to hardware (`src/output/`).
* Visualization data is computed entirely in Rust by `SpectrumAnalyzer` (Hann windowing, real FFT, 24 logarithmic bands, temporal smoothing).
* Only the computed 24 float magnitudes (`VisualizerFrameDto`) cross the FFI boundary to Flutter.

---

## 4. Verification and Acceptance Criteria Traceability

* **AC-07 (Bridge Library Compilation):** Passes clean compilation under both `--features flutter` and default core-only modes.
* **AC-08 (Bridge Export Invariants):** Public functions defined in `src/bridge/api.rs`, exported via `frb_generated.rs`.
* **AC-09 (Bridge Safety Invariants):** All panics caught or avoided; `Result`s returned across boundary.
* **AC-10 (Single Playback Controller):** Guaranteed by `OnceLock<Arc<Mutex<Option<BridgeService>>>>`.
* **AC-11 (Bridge Logging):** Handled safely through standard logging mechanisms.
* **AC-12 (Graceful Bridge Teardown):** `bridge_shutdown()` safely drops the controller, closing active streams.
* **AC-24 (Zero Raw PCM over FFI):** Confirmed; spectrum frames contain only 24 normalized floats.

```