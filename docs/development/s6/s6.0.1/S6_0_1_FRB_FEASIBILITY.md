# S6.0.1 Flutter Rust Bridge (FRB) Feasibility & Integration Blueprint

* **Document ID:** `S6_0_1_FRB_FEASIBILITY`
* **Sprint:** S6.0.1 (Architecture & System Discovery Baseline)
* **Author:** Engineering Team
* **Status:** APPROVED
* **Target Codebase:** `v-0.0.5` (`1e284cc6e2c94515597f477f11c7054f00017249`)
* **Date:** March 2025

---

## 1. Executive Summary

This document establishes the architectural blueprint for integrating Flutter Rust Bridge (FRB) into SONAR. FRB provides high-performance, strongly-typed, bidirectional FFI bindings between the Dart UI runtime and the Rust core audio engine.

> **Fundamental Architectural Rule:**
> FRB is strictly a **Control and Event Plane** bridge. Under no circumstances are raw PCM audio buffers transmitted across the Dart-Rust FFI boundary.

The Rust core retains complete ownership of audio file decoding, sample rate conversion, ring buffer queuing, and hardware stream delivery via CPAL. The Dart/Flutter layer functions strictly as a reactive presentation client.

---

## 2. FRB Architectural Boundary & Data Flow

```text
┌────────────────────────────────────────────────────────────────────────┐
│                        DART / FLUTTER LAYER                            │
│                                                                        │
│   [Flutter UI Views] ◄────────────── [UI State Controllers (Riverpod)] │
│           │                                      ▲                     │
│           │ Direct Async Commands                │ Stream Subscriptions│
│           ▼                                      │                     │
│  ┌──────────────────────────────────────────────────────────────────┐  │
│  │                    FRB Generated Dart Client                     │  │
│  └──────────────────────────────────┬───────────────────────────────┘  │
└─────────────────────────────────────┼──────────────────────────────────┘
                                      │ C-ABI / Dart Native Ports
┌─────────────────────────────────────┼──────────────────────────────────┐
│  ┌──────────────────────────────────▼───────────────────────────────┐  │
│  │                    FRB Generated Rust Wrapper                    │  │
│  └──────────────────────────────────┬───────────────────────────────┘  │
│                                     │ Dispatch / Poll                  │
│                                     ▼                                  │
│                        RUST CORE AUDIO ENGINE                          │
│                                                                        │
│   ┌───────────────────────────┐      ┌──────────────────────────────┐  │
│   │   PlaybackController      │      │       SpectrumState          │  │
│   │   - Command Dispatch      │      │       - Atomic Magnitudes    │  │
│   │   - Snapshot Polling      │      │       - Decimated UI Stream  │  │
│   └─────────────┬─────────────┘      └──────────────▲───────────────┘  │
│                 │                                   │                  │
│                 ▼                                   │ (Mono Tap)       │
│   ┌───────────────────────────┐      ┌──────────────┴───────────────┐  │
│   │   AudioDecoder Worker     ├─────►│ Lock-Free SPSC Ring Buffer   │  │
│   └───────────────────────────┘      └──────────────┬───────────────┘  │
│                                                     │ Drain            │
│                                                     ▼                  │
│                                      ┌──────────────────────────────┐  │
│                                      │ Real-Time CPAL Audio Stream  │  │
│                                      └──────────────────────────────┘  │
└────────────────────────────────────────────────────────────────────────┘

```

---

## 3. Boundary Type Contracts & RPC Interface

### 3.1 DTO (Data Transfer Object) Specifications

All types exposed across the bridge derive `serde::Serialize`, `serde::Deserialize`, and `flutter_rust_bridge::frb`.

```rust
// Proposed Rust API exposed to Flutter via FRB

#[derive(Debug, Clone, PartialEq)]
pub enum PlayerStatus {
    Idle,
    Playing,
    Paused,
    Stopped,
    Error(String),
}

#[derive(Debug, Clone)]
pub struct TrackMetadataDto {
    pub file_path: String,
    pub title: Option<String>,
    pub artist: Option<String>,
    pub album: Option<String>,
    pub duration_ms: u64,
    pub sample_rate: u32,
    pub channels: u16,
    pub format: String,
}

#[derive(Debug, Clone)]
pub struct PlaybackSnapshotDto {
    pub status: PlayerStatus,
    pub current_position_ms: u64,
    pub duration_ms: u64,
    pub volume: f32,
    pub is_muted: bool,
    pub active_track: Option<TrackMetadataDto>,
}

#[derive(Debug, Clone)]
pub struct VisualizerFrameDto {
    /// 16 to 64 normalized frequency bin magnitudes (0.0 to 1.0)
    pub bin_magnitudes: Vec<f32>,
}

```

### 3.2 Command Functions (Dart -> Rust RPC)

```rust
// FRB Entrypoint Functions

pub fn sonar_init_engine() -> Result<(), String> {
    // Initializes logging, audio engine controllers, and persistence state
    Ok(())
}

pub fn sonar_load_file(path: String) -> Result<TrackMetadataDto, String> {
    // Probes audio file, verifies decoder support, prepares playback
    todo!()
}

pub fn sonar_play() -> Result<(), String> {
    // Sends Play command to PlaybackController
    todo!()
}

pub fn sonar_pause() -> Result<(), String> {
    // Sends Pause command to PlaybackController
    todo!()
}

pub fn sonar_stop() -> Result<(), String> {
    // Sends Stop command to PlaybackController
    todo!()
}

pub fn sonar_seek(position_ms: u64) -> Result<(), String> {
    // Sends Seek command to PlaybackController
    todo!()
}

pub fn sonar_set_volume(volume: f32) -> Result<(), String> {
    // Updates playback volume (0.0 to 1.0)
    todo!()
}

```

### 3.3 Event Streaming (Rust -> Dart)

* **Playback State Stream:**
* Emits `PlaybackSnapshotDto` upon state changes (`play`, `pause`, `stop`, track completion) or at a steady 10 Hz ticker for position progression.
* FRB signature: `pub fn sonar_subscribe_playback_events(sink: StreamSink<PlaybackSnapshotDto>)`


* **Visualizer Spectrum Stream:**
* Emits `VisualizerFrameDto` at 30 Hz or 60 Hz for UI rendering.
* Rust side pulls magnitudes from `SpectrumState`, quantizes them into normalized bins, and pushes them to `StreamSink<VisualizerFrameDto>`.



---

## 4. FRB Version Evaluation: FRB v2 vs FRB v1

| Evaluation Criterion | FRB v1 (Legacy) | FRB v2 (Recommended for S6) |
| --- | --- | --- |
| **Code Generation Model** | Monolithic `api.rs` input file; heavy boilerplate | Multi-file, modular Rust struct/impl parsing |
| **Type Support** | Limited Rust standard types; complex nested enums required boxing | Full Rust type support (arbitrary structs, enums, standard library types) |
| **Stream Management** | `StreamSink<T>` required manual lifetime handling | Native Dart `Stream<T>` integration with clean cancellation |
| **Async Rust Runtime** | Requires global `tokio` or manual worker threading | Seamless async Rust support without mandatory heavy runtimes |
| **Build Integration** | Complex CMake / custom gradle scripts | Native `flutter_rust_bridge_codegen` integrated with Flutter build runner |

**Decision:** Sonar will adopt **FRB v2** (`flutter_rust_bridge 2.0+`).

---

## 5. Threading & Concurrency Safety Matrix

```text
┌─────────────────────────┬──────────────────────┬──────────────────────────────────────────┐
│ Thread                  │ Isolation Boundary   │ Allowed Operations                       │
├─────────────────────────┼──────────────────────┼──────────────────────────────────────────┤
│ Dart UI Thread          │ Flutter Engine       │ UI rendering, widget tree layout,        │
│                         │                      │ user gesture event dispatching           │
├─────────────────────────┼──────────────────────┼──────────────────────────────────────────┤
│ FRB Dispatch Thread     │ Rust FFI Boundary    │ Command serialization, channel routing,   │
│ (Dart Native Pool)      │                      │ async future resolution                  │
├─────────────────────────┼──────────────────────┼──────────────────────────────────────────┤
│ Rust Decoder Thread     │ Background Worker    │ Symphonia packet decode, linear sample   │
│                         │                      │ resampling, backpressure ring push       │
├─────────────────────────┼──────────────────────┼──────────────────────────────────────────┤
│ Rust Analyzer Thread    │ Background Worker    │ Mono sample buffer drain, Hann windowing,│
│                         │                      │ Radix-2 FFT calculation, magnitude write │
├─────────────────────────┼──────────────────────┼──────────────────────────────────────────┤
│ Real-Time Audio Thread  │ CPAL / OS Driver     │ Lock-free SPSC ring buffer drain,        │
│ (AAudio / WASAPI)       │                      │ zero FFI, zero mutex, zero disk/network  │
└─────────────────────────┴──────────────────────┴──────────────────────────────────────────┘

```

---

## 6. S6.0.2 Implementation Roadmap for FRB

* **Step 1 (S6.0.2):** Define `sonar_bridge` module containing pure DTOs and command definitions.
* **Step 2 (S6.0.2):** Configure `flutter_rust_bridge_codegen` build configuration in `flutter_rust_bridge.yaml`.
* **Step 3 (S6.0.2):** Implement `PlaybackDataSource` adapter backed by FRB `StreamSink`.
* **Step 4 (S6.0.2):** Validate round-trip Dart -> Rust -> Dart latency (< 1 ms command response).

```