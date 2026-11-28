# SONAR S5 — Architectural Improvement & Change Proposal

**Sprint:** S5 — Provider Feasibility & Hybrid Architecture Investigation  
**Phase:** 5 — Architectural Improvement Assessment  
**Date:** 2026-11-28  
**Author:** Junior Developer (S5 Engineering Brief)  
**Governing ADR:** `docs/decisions/ADR-0006-APPLICATION-LAYER-AND-PROVIDER-BOUNDARY.md`  

---

## 1. Executive Summary & Assessment Outcome

Per §10 of the S5 Engineering Brief, three outcomes were evaluated:
- **Outcome A:** Existing architecture is completely sufficient; no changes needed.
- **Outcome B:** Small, justified architectural improvement required to establish necessary application and provider boundaries.
- **Outcome C:** Major workspace restructuring required.

### Formal Determination: **Outcome B (Controlled Application Boundary Improvement)**

The existing S1–S4 audio engine (`src/pipeline/`, `src/output/`, `src/decoder/`, `src/visualization/`, and `src/playback/`) is well-designed, strictly isolated, lock-free, and thoroughly validated (82/82 automated tests passing). However, the composition root currently lives directly in `src/cli/commands.rs::execute_play()`, binding single local files directly to the terminal UI event loop.

To support S6 capabilities (catalogue search, multi-track playback queue, Jamendo/Internet Archive streaming, and future desktop frontends), we propose introducing a **Shared Application Core** without modifying the underlying audio engine.

---

## 2. Impact Analysis: Affected vs. Protected Subsystems

```
+-------------------------------------------------------------------------+
| PROPOSED S6 SYSTEM TOPOLOGY |
| |
| [NEW] Presentation Layer |
| - src/tui/ (Refactored to bind to ApplicationService) |
| - [Future] src/desktop/ (Binds to ApplicationService) |
| |
| [NEW] Application Core Layer |
| - src/domain/ (Track, Queue, Playlist, TrackUri) |
| - src/app/ (ApplicationService, Command/Query/Event Bus) |
| |
| [NEW] Service & Provider Layer |
| - src/provider/ (MusicProvider trait, Local & Jamendo providers) |
| - src/stream/ (HttpStreamDecoder bridge) |
| |
| ===================================================================== |
| [UNTOUCHED & PROTECTED] Audio Engine Subsystems (S1-S4 Core) |
| - src/playback/ (PlaybackController, DecoderWorker, State Machine) |
| - src/pipeline/ (PcmAdapter, Lock-free SPSC Ring Buffer) |
| - src/output/ (CPAL WASAPI AudioSink, Atomic SharedAudioControls) |
| - src/decoder/ (Symphonia format decoders, PcmChunk) |
| - src/visualization/ (Radix-2 FFT, Hann window, 24-bar Spectrum) |
+-------------------------------------------------------------------------+
```

### 2.1 Subsystems Unchanged & Strictly Protected
- **`src/decoder/`**: Retains Symphonia demuxing, PCM chunk models, and container sniffers.
- **`src/pipeline/`**: Retains bounded SPSC ring buffer, sample-rate linear resampler, and channel mixdown.
- **`src/output/`**: Retains real-time CPAL audio sink, WASAPI callback, and atomic volume/mute controls.
- **`src/playback/`**: Retains `PlaybackController` and `DecoderWorker`. Online streams are supplied via `load_custom(Box::new(stream_decoder), sink)` without internal changes.
- **`src/visualization/`**: Retains Radix-2 FFT and spectrum smoothing.

### 2.2 Subsystems Extended / Introduced in S6
- **`src/domain/` (New):** Pure business entities (`Track`, `TrackUri`, `PlaybackQueue`, `RepeatMode`).
- **`src/app/` (New):** `ApplicationService` acting as the central facade for UI commands, queries, and event distribution.
- **`src/provider/` (New):** `MusicProvider` trait with `LocalMusicProvider` (wrapping local files) and `JamendoMusicProvider` (handling REST search and stream URL resolution).
- **`src/tui/` (Refactored):** `run_app()` receives `ApplicationService` instead of owning `PlaybackController` directly.

---

## 3. Incremental Migration Strategy (S6 Implementation Roadmap)

The transition will follow four strictly incremental, non-breaking stages:

1. **Stage 1 — Domain & Queue Foundation:**
   - Implement `src/domain/mod.rs` with unit-tested `Track`, `TrackUri`, and `PlaybackQueue` models.
2. **Stage 2 — MusicProvider Abstraction & Local Provider:**
   - Define `MusicProvider` trait.
   - Implement `LocalMusicProvider` routing local file URIs (`sonar://local/...`) into the existing `FileDecoder`.
3. **Stage 3 — ApplicationService & TUI Wiring:**
   - Introduce `ApplicationService` coordinating queue progression and `PlaybackController`.
   - Update `run_app()` to dispatch `AppCommand` and subscribe to `AppEvent`.
   - Verify `sonar play <FILE>` behaves identically (regression validation).
4. **Stage 4 — Online Provider Integration (Jamendo):**
   - Introduce `JamendoMusicProvider` with catalogue search and HTTP stream decoding.
   - Wire interactive search view in TUI.

---

## 4. Rollback & Safety Considerations

- **Non-breaking Fallback:** The existing CLI command handlers (`devices`, `doctor`, `inspect`, `decode`) remain directly connected to their respective subsystems.
- **Automated Regression Suite:** The existing 82 automated tests will run alongside new domain/queue test suites to guarantee zero regression of S1–S4 audio capabilities.

---

## 5. Phase 5 Deliverable Exit Criteria Verification

| Exit Criterion | Status | Evidence |
|---|---|---|
| Outcome determination justified | ✅ Complete | Section 1 (Outcome B selected) |
| Impact analysis completed | ✅ Complete | Section 2 (Topology diagram & mapping) |
| Protected subsystems documented | ✅ Complete | Section 2.1 |
| Incremental migration plan defined | ✅ Complete | Section 3 (4-stage roadmap) |
| Governing ADR referenced | ✅ Complete | ADR-0006 (`docs/decisions/`) |