# SONAR — Product Engineering Roadmap

## Milestone Schedule

- [x] **Sprint S1 — Project Bootstrap & Engineering Foundation**
  - Standalone Rust binary + library package (`sonar`).
  - Standardized development tooling, Git hygiene, and CI pipeline (Windows x64 MSVC).
  - Architecture blueprint and ADR-0001 initial architecture.

- [x] **Sprint S2 — Audio Device Discovery & Diagnostics**
  - CPAL integration with WASAPI backend support.
  - Platform audio host discovery and default host identification.
  - Output device enumeration with driver and GUID metadata.
  - Deep configuration inspection: sample formats, rates (up to 384 kHz), and buffer bounds.
  - Resilient diagnostics service (`AudioSystemReport`) with error isolation.
  - Interactive CLI diagnostics: `sonar devices`, `sonar devices --verbose`, `sonar doctor`.
  - ADR-0002 documentation and sprint closure report.

- [ ] **Sprint S3 — Audio File Decoding & Stream Buffer Architecture**
  - Audio container demuxing and decoding via Symphonia.
  - Support for lossless and lossy formats: WAV, FLAC, MP3, AAC.
  - SPSC (Single-Producer Single-Consumer) lock-free ring buffer for decoded PCM frames.
  - Format resampler and channel remixing abstractions.

- [ ] **Sprint S4 — Real-Time Playback Engine & Transport Controls**
  - Low-latency CPAL audio output stream management.
  - Real-time audio callback thread with underrun protection.
  - Transport state machine: Play, Pause, Stop, Seek, Volume attenuation.

- [ ] **Sprint S5 — Real-Time FFT Spectral Analysis**
  - High-performance discrete FFT via `rustfft`.
  - Windowing functions (Hann, Blackman-Harris) and frequency binning.
  - Lock-free spectrum data sharing with UI thread.

- [ ] **Sprint S6 — Terminal User Interface (TUI)**
  - Keyboard-driven interactive terminal interface via `ratatui` and `crossterm`.
  - Real-time spectrum visualizer, track metadata display, and progress bar.

- [ ] **Sprint S7 — Track Queue & Music Library Management**
  - Local directory indexing, playlist management, and metadata tagging.

- [ ] **Sprint S8 — Hardening, Optimization & Release Packaging**
  - Latency profiling, memory footprint optimization, standalone Windows installers.