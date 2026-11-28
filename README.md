# SONAR

**SONAR** is a performance-oriented, keyboard-driven terminal music player written in Rust for Windows 10/11 x64 (`WASAPI` via `CPAL`).

Current Sprint Baseline: **SONAR-S4 (`FIRST SOUND` — Realtime Playback & Terminal Experience)**

---

## Capabilities

- **Realtime Audio Playback (`S4`):** Low-latency local audio playback over Windows WASAPI with a dedicated Symphonia decoder worker thread, format/sample-rate adaptation (`PcmAdapter`), and a wait-free bounded Single-Producer Single-Consumer (`SPSC`) atomic ring buffer.
- **Interactive Terminal UI (`S4`):** Restrained dark cyan/emerald terminal interface built with `ratatui` and `crossterm`, featuring track metadata, real-time progress gauge, volume/mute badges, active output device readout, and a panic-safe `TerminalGuard`.
- **Live Frequency Spectrum (`S4`):** Non-blocking audio tap feeding a 1024-point Hann-windowed Radix-2 Cooley-Tukey FFT analyzer rendering 24 smoothed logarithmic frequency bars at ~30 FPS.
- **Multi-Format Audio Decoding (`S3`):** Container probing and incremental packet-by-packet PCM decoding for **WAV**, **FLAC**, **MP3**, and **OGG/Vorbis** via `Symphonia`.
- **Audio Device Discovery & Diagnostics (`S2`):** Host enumeration, output device inspection, supported stream configuration ranges, and automated health diagnostics (`sonar doctor`).

---

## CLI Usage

```bash
# Play an audio file in the interactive terminal UI
cargo run --release -- play <FILE>

# List available audio output devices
cargo run -- devices
cargo run -- devices --verbose

# Run comprehensive audio subsystem diagnostics
cargo run -- doctor

# Inspect audio container, codec, track properties, and metadata tags
cargo run -- inspect <FILE>

# Test-decode an audio file through EOF and report acoustic statistics
cargo run -- decode <FILE>

# Display help and version information
cargo run -- --help
cargo run -- --version

```

---

## Interactive TUI Keyboard Controls

| Key | Action |
| --- | --- |
| `Space` | Toggle Play / Pause |
| `S` | Stop playback |
| `+` / `=` / `Up` | Increase volume (+5%) |
| `-` / `_` / `Down` | Decrease volume (-5%) |
| `M` | Toggle Mute |
| `Q` / `Esc` | Cleanly shut down playback and restore terminal |

---

## Verification & Quality Gates

```bash
cargo fmt --all -- --check
cargo clippy --all-targets --all-features -- -D warnings
cargo test --all-targets
cargo build --release

```

---

## Documentation Index

* System Architecture
* Development Guide
* ADR-0001: Initial Architecture
* ADR-0002: Audio Device Discovery
* ADR-0003: Audio Decoding & PCM Pipeline
* ADR-0004: Realtime Playback Architecture
* ADR-0005: Terminal UI Architecture
* S4 Current State Report
* S4 Engineering Report

```
