# SONAR S5 — S6 Implementation Roadmap & Hybrid Engine Blueprint

**Sprint:** S5 — Provider Feasibility & Hybrid Architecture Investigation  
**Phase:** 6 — Sprint Deliverables Completion  
**Date:** 2026-11-28  
**Author:** Junior Developer (S5 Engineering Brief)  
**Governing ADR:** `docs/decisions/ADR-0006-APPLICATION-LAYER-AND-PROVIDER-BOUNDARY.md`  

---

## 1. Executive Summary

This roadmap defines the implementation plan for **Sprint S6 (Hybrid Core & Legal Streaming Integration)**.

Following the conclusions of the S5 investigation:
- **Audio Engine:** Preserved intact (`src/pipeline/`, `src/output/`, `src/decoder/`, `src/visualization/`, `src/playback/`).
- **Architecture Outcome:** Outcome B (Shared In-Crate Application Core).
- **Initial Online Provider:** Jamendo Music Platform (Legal Creative Commons streaming via official REST API).
- **Core Capabilities:** Multi-track Queue, Track URIs, Catalogue Search, and Decoupled Presentation Layer.

---

## 2. Sprint S6 Work Breakdown Structure (WBS)

```text
Sprint S6: Hybrid Core & Legal Streaming Integration
│
├── S6.1: Domain Models & Queue Management Subsystem
│ ├── 1.1 Implement src/domain/track.rs (Track, TrackId, TrackUri, Metadata)
│ ├── 1.2 Implement src/domain/queue.rs (PlaybackQueue, History, Shuffle, Repeat)
│ └── 1.3 Add domain unit test suite (tests/domain_tests.rs)
│
├── S6.2: Shared Application Core & Event Coordination
│ ├── 2.1 Implement src/app/command.rs (AppCommand definitions)
│ ├── 2.2 Implement src/app/event.rs (AppEvent broadcast bus)
│ ├── 2.3 Implement src/app/service.rs (ApplicationService facade)
│ └── 2.4 Wire ApplicationService to existing PlaybackController
│
├── S6.3: Provider Infrastructure & Local Provider Migration
│ ├── 3.1 Implement src/provider/mod.rs (MusicProvider & ProviderCapabilities traits)
│ ├── 3.2 Implement src/provider/local.rs (LocalMusicProvider wrapping Symphonia)
│ ├── 3.3 Register LocalMusicProvider in ProviderRegistry
│ └── 3.4 Verify backwards-compatible sonar play <FILE> execution
│
├── S6.4: Online Provider Integration (Jamendo CC Streaming)
│ ├── 4.1 Introduce minimal async networking (reqwest + tokio background tasks)
│ ├── 4.2 Implement src/provider/jamendo.rs (Catalogue search & metadata)
│ ├── 4.3 Implement src/stream/http.rs (HttpStreamDecoder implementing AudioDecoder)
│ └── 4.4 Feed Jamendo HTTP streams to existing DecoderWorker via load_custom()
│
├── S6.5: Terminal UI Presentation Upgrades
│ ├── 5.1 Refactor src/tui/app.rs to bind to ApplicationService
│ ├── 5.2 Add interactive Queue View widget to Ratatui layout
│ ├── 5.3 Add interactive Catalogue Search & Results View widget
│ └── 5.4 Update keybindings (Tab to switch views, / to search, Enter to play)
│
└── S6.6: Integration Testing & Verification
├── 6.1 Automated queue lifecycle integration tests
├── 6.2 Mock online provider HTTP streaming tests
└── 6.3 Real-device WASAPI multi-track playback validation
```

---

## 3. Detailed S6 Milestone Specifications

### Milestone 1: Domain & Queue Foundation (S6.1)
- **Goal:** Pure, test-driven business logic for tracks and playback queues.
- **Deliverables:**
  - `TrackUri` parser: `sonar://local/...` and `sonar://jamendo/...`.
  - `PlaybackQueue` with full unit test coverage (adding, removing, next, previous, shuffle, repeat-all, repeat-one).
- **Risk:** Zero risk to audio engine; pure synchronous Rust logic.

### Milestone 2: Application Layer Boundary (S6.2)
- **Goal:** Introduce `ApplicationService` as the single point of entry for user actions.
- **Deliverables:**
  - `ApplicationService::new(controller, queue, providers)`.
  - Asynchronous event broadcast channel (`tokio::sync::broadcast`) for reactive UI updates.
- **Preservation Verification:** Ensure existing `PlaybackController` state transitions (`Ready`, `Playing`, `Paused`, `Completed`) trigger appropriate queue progressions.

### Milestone 3: MusicProvider Trait & Local Migration (S6.3)
- **Goal:** Abstract music sources behind the `MusicProvider` trait.
- **Deliverables:**
  - `MusicProvider` trait with capability queries.
  - `LocalMusicProvider` taking over local file discovery and metadata extraction from `src/cli/commands.rs`.

### Milestone 4: Jamendo Online Streaming Integration (S6.4)
- **Goal:** Deliver the first legal online streaming music capability.
- **Deliverables:**
  - `JamendoMusicProvider` using Jamendo's official free developer API.
  - `HttpStreamDecoder` buffering remote HTTP chunks and exposing standard `AudioDecoder::next_chunk()`.
  - Connect remote streams to `PlaybackController::load_custom()`.
- **Audio Thread Isolation:** Confirm network requests occur in Tokio background workers; real-time audio thread continues touching only lock-free SPSC buffer.

### Milestone 5: Terminal UI Upgrades (S6.5)
- **Goal:** Transform the single-file player into a complete terminal music browser.
- **Deliverables:**
  - Split Ratatui layout: Track Header, FFT Spectrum Analyzer, Interactive Queue List, Search Overlay.
  - Full keyboard navigation for searching, enqueuing, and browsing tracks.

---

## 4. Future Roadmap Preview (Post-S6)

| Sprint | Scope | Key Deliverables |
|---|---|---|
| **S7** | Library & Persistence | Local music directory scanner, SQLite caching (`rusqlite`), custom user playlists. |
| **S8** | Secondary Providers & Metadata | Internet Archive live concerts, Spotify/MusicBrainz rich metadata resolution. |
| **S9** | Desktop GUI Frontend | Shared `ApplicationService` binding to Tauri / Slint / egui desktop window. |
| **S10**| Advanced Audio & DSP | Equalizer filters, ReplayGain normalization, gapless track transitions. |

---

## 5. Phase 6 Deliverable Exit Criteria Verification

| Exit Criterion | Status | Evidence |
|---|---|---|
| Concrete S6 WBS defined | ✅ Complete | Section 2 |
| Foundational vs. Provider vs. UI milestones separated | ✅ Complete | Section 3 |
| Audio engine preservation explicitly verified | ✅ Complete | Milestone 2 & 4 specifications |
| Long-term post-S6 roadmap established | ✅ Complete | Section 4 |