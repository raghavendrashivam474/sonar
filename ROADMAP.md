# SONAR — Product Engineering Roadmap

## Milestone Schedule

### Sprint S1 — Project Bootstrap & Engineering Foundation

* Standalone Rust binary + library package (`sonar`).
* Standardized development tooling, Git hygiene, and CI pipeline (Windows x64 MSVC).
* Architecture blueprint and ADR-0001 initial architecture.

### Sprint S2 — Audio Device Discovery & Diagnostics

* CPAL integration with WASAPI backend support.
* Platform audio host discovery and default host identification.
* Output device enumeration with driver and GUID metadata.
* Interactive CLI diagnostics: `sonar devices`, `sonar devices --verbose`, `sonar doctor`.
* ADR-0002 documentation.

### Sprint S3 — Audio File Decoding & Stream Buffer Architecture

* Audio container demuxing and decoding via Symphonia (WAV, FLAC, MP3, OGG).
* Lock-free bounded SPSC atomic ring buffer for decoded PCM frames.
* Format resampler, channel remixing, and clamping abstractions (`PcmAdapter`).
* ADR-0003 documentation.

### Sprint S4 — Real-Time Playback Engine & Terminal Experience

* Low-latency CPAL audio output stream management and real-time audio callback.
* Playback controller state machine: Load, Play, Pause, Stop, Volume, Mute.
* Ratatui interactive terminal user interface with live spectrum visualizer.
* ADR-0004 and ADR-0005 documentation.

### Sprint S5 — Provider Feasibility & Hybrid Architecture Investigation

* Technical feasibility study for legal online streaming providers (Jamendo, Archive.org).
* Cross-platform evaluation of Flutter Rust Bridge and SQLite persistence.
* ADR-0006 proposed application core boundary.

### Sprint S6.0.1 — Master System Audit & Cross-Platform Baseline

* Comprehensive codebase module inventory and real-time concurrency audit.
* Android audio backend feasibility matrix (AAudio, Oboe, CPAL).
* Identification of callback scratch allocation and logging diagnostic sites.

### Sprint S6.0.2 — Architecture Contract Finalization & Core Engine Hardening

* Technology-agnostic subsystem architecture contracts (Domain, Engine, App, Infra, Platform, Presentation).
* Cargo feature gating (`cli`, `tui`, `flutter`).
* Hardened real-time audio callback eliminating dynamic heap allocations.
* Structured non-blocking logging via `log` facade.
* ADR-0007 accepted architecture specification.

### Sprint S6.1 — Domain Models & Queue Foundation

* Domain entities: `Track`, `Artist`, `Album`, `Playlist`, `PlaybackQueue`.
* Invariant validation, shuffle, repeat modes, and queue reordering.

### Sprint S6.2 — Shared Application Core

* Unified `ApplicationService` facade with Command/Query/Event dispatch.
* State machine expansion for multi-track gapless transition.

### Sprint S6.3 — Provider Infrastructure & Local Library

* SQLite metadata storage via `rusqlite` bundled with FTS5 search.
* Local music folder scanner and metadata indexer.

### Sprint S6.4 — Online Provider Integration

* Jamendo API and Internet Archive streaming client integration.

### Sprint S6.5 — Desktop Application Integration

* Flutter Desktop GUI via Flutter Rust Bridge v2.
* Windows SMTC, Linux MPRIS, and macOS media key integration.

### Sprint S6.6 — Android Integration & Native Capabilities

* Kotlin platform adapter: `MediaSessionCompat`, `AudioFocusChangeListener`, `BECOMING_NOISY` handler.
* Android foreground playback service for background playback.

### Sprint S6.7 — Cross-Platform Verification & Release

* End-to-end integration verification across Desktop and Android.