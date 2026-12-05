# SONAR — S6.1 Integration & Compatibility Specification

**Sprint:** S6.1 — Domain Models & Queue Foundation  
**Status:** Complete & Verified  

---

## 1. Boundary Matrix & Compatibility Guarantees

| Boundary | Impact | Status |
|---|---|---|
| **Audio Engine (`src/audio/`, `src/output/`, `src/pipeline/`)** | Zero changes. The real-time CPAL callback and SPSC ring buffer remain completely untouched. No domain objects enter the render path. | **PROTECTED / ZERO IMPACT** |
| **Decoding Subsystem (`src/decoder/`)** | Probing and decoding continue producing `AudioFileMetadata`. `Track::from_metadata(&AudioFileMetadata)` provides non-intrusive domain translation. | **COMPATIBLE** |
| **Playback Controller (`src/playback/`)** | `PlaybackController` remains the sole, canonical playback coordinator. `PlaybackDomainState` maps bidirectionally to/from `crate::playback::PlaybackState`. | **SINGLE AUTHORITY PRESERVED** |
| **Bridge & FFI Layer (`src/bridge/`)** | Bridge DTOs (`TrackDto`, `PlaybackSnapshotDto`, `VisualizerFrameDto`) remain separate from internal domain models. Added non-intrusive `TrackDto::from_domain_track` adapter. | **FFI CONTRACT PRESERVED** |
| **Presentation (CLI & TUI)** | CLI commands and Ratatui terminal UI compile and pass all tests unchanged. | **COMPATIBLE** |
| **Headless Build (`--no-default-features`)** | `src/domain/` compiles with Rust `std` only; 100% testable without audio hardware or UI dependencies. | **VERIFIED** |