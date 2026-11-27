# SONAR

> **Performance-oriented, keyboard-driven terminal music player written in Rust.**

[![Status: S1 Operational](https://img.shields.io/badge/Sprint-S1%20Operational-brightgreen)](#roadmap)
[![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg)](../../LICENSE)
[![Platform: Windows x64](https://img.shields.io/badge/Platform-Windows%20x64%20(MSVC)-lightgrey)](#prerequisites)

---

## 1. Overview

SONAR is a low-latency, resource-efficient, terminal-native audio player designed for audiophiles and terminal enthusiasts. It combines robust audio decoding, lock-free real-time visualization, and an ergonomic keyboard-driven terminal interface.

---

## 2. Capability Status Matrix

| Capability / Feature | Status | Target Sprint | Notes |
| :--- | :---: | :---: | :--- |
| **Foundation & Package Harness** | **Implemented** | S1 | Dual binary/library, CI & ADR setup |
| **Audio Device Discovery & Diagnostics** | *Planned* | S2 | WASAPI / CPAL device enumeration |
| **Multi-Format Audio Decoding** | *Planned* | S3 | WAV, MP3, FLAC via Symphonia |
| **Lock-Free Playback Engine** | *Planned* | S4 | Real-time audio stream pipeline |
| **Transport Controls & Queue Engine** | *Planned* | S5 | Play/pause, seek, volume, track queues |
| **Real-Time FFT Audio Intelligence** | *Planned* | S6 | Fast Fourier Transform spectrum analysis |
| **Matrix-Inspired Terminal UI** | *Planned* | S7 | Ratatui + Crossterm TUI interface |
| **Library Management & Portable Release** | *Planned* | S8 | Metadata scanning, Windows portable binary |

---

## 3. Technology Stack (Provisional & Scheduled)

- **Language & Runtime:** Rust (2021 edition, stable `x86_64-pc-windows-msvc`)
- **Audio Output:** [CPAL](https://github.com/RustAudio/cpal) *(S2+)*
- **Audio Decoding:** [Symphonia](https://github.com/pdeljanov/Symphonia) *(S3+)*
- **Frequency Analysis:** [RustFFT](https://github.com/ejmahler/RustFFT) *(S6)*
- **Terminal User Interface:** [Ratatui](https://github.com/ratatui-org/ratatui) + [Crossterm](https://github.com/crossterm-rs/crossterm) *(S7)*

---

## 4. Prerequisites

- **Operating System:** Windows 10/11 x64
- **Rust Toolchain:** `stable-x86_64-pc-windows-msvc` (Rust 1.80+)
- **Build Tool:** `cargo`

---

## 5. Quickstart & Verification

```powershell
# Navigate to package directory
cd sonar

# Check compilation
cargo check

# Run unit and integration tests
cargo test

# Run linter and format validation
cargo fmt --check
cargo clippy --all-targets --all-features -- -D warnings

# Execute binary
cargo run

# Build optimized release artifact
cargo build --release
```

## 6. Architecture & Documentation

- Architecture Design & Principles
- Sprint Roadmap (S1–S8)
- Development & Contribution Guide
- Architecture Decision Records (ADRs)