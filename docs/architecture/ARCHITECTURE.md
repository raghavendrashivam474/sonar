# SONAR — Architecture Specification

## 1. System Overview

SONAR is a performance-oriented, keyboard-driven terminal music player engineered in Rust for modern operating systems, with primary operational baselines on Windows 10/11 x64 (MSVC).

The engine follows a multi-tier modular architecture designed to keep high-frequency real-time audio threads strictly isolated from decoding workloads, terminal rendering loops, and operating system device discovery.

## 2. Layered Architecture
+------------------------------------------------------------------+
| Command Line Interface (CLI) |
| src/cli/ (commands: devices, doctor, version) |
+------------------------------------------------------------------+
|
+------------------------------------------------------------------+
| Diagnostics & Health Service |
| src/diagnostics/ (report, health aggregation) |
+------------------------------------------------------------------+
|
+------------------------------------------------------------------+
| Audio Subsystem Layer (CPAL) |
| src/audio/host.rs - Host discovery & lifecycle (WASAPI) |
| src/audio/device.rs - Output endpoint enumeration & metadata |
| src/audio/config.rs - Sample format & rate range inspection |
+------------------------------------------------------------------+
|
+------------------------------------------------------------------+
| Operating System Audio Subsystem |
| Windows Audio Session API (WASAPI) |
+------------------------------------------------------------------+

text


## 3. Subsystem Breakdown

### 3.1 Audio Subsystem (`src/audio/`)
- **Host Management (`host.rs`)**: Discovers registered audio backends (`cpal::available_hosts()`) and verifies host initialization. Windows default: WASAPI.
- **Device Management (`device.rs`)**: Enumerates output-capable endpoints, resolves default endpoints, queries GUIDs and driver names, with per-device fault isolation.
- **Stream Configuration (`config.rs`)**: Inspects supported sample rates, channel layouts, sample formats (`U8`, `I16`, `I24`, `I32`, `I64`, `F32`, `F64`), and buffer frame ranges.

### 3.2 Diagnostics Subsystem (`src/diagnostics/`)
- Encapsulates system health checks into pure data models (`AudioSystemReport`).
- Generates human-readable terminal output for standard device listings, verbose configuration tables, and subsystem health reports (`sonar doctor`).
- Aggregates non-fatal warnings without terminating diagnostic scans.

### 3.3 CLI Layer (`src/cli/`)
- Routes CLI invocations to application services without containing CPAL or backend logic.
- Implements deterministic process exit codes (`0` success, `1` invalid arguments, `2` fatal failure).

## 4. Planned Subsystems (Future Sprints)
- **Audio Decoder & Stream Buffer (Sprint S3)**: Multi-format audio decoding (WAV, FLAC, MP3 via Symphonia) into raw PCM ring buffers.
- **Audio Playback Engine (Sprint S4)**: Real-time audio playback callback thread and playback controls.
- **Real-Time FFT Analyzer (Sprint S5)**: Fast Fourier Transform frequency analysis over output samples.
- **Terminal UI Visualization (Sprint S6)**: Interactive keyboard-driven Ratatui interface.