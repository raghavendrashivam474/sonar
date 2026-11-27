# SONAR — Engineering Sprint Roadmap

This document outlines the completed, active, and planned engineering sprints for the SONAR project.

| Sprint ID | Sprint Name | Status | Focus & Deliverables |
| :--- | :--- | :---: | :--- |
| **SONAR-S1** | **Project Bootstrap & Engineering Foundation** | **Completed** | Repository harness, binary/lib targets, zero-dependency foundation, ADR-0001, CI workflow. |
| **SONAR-S2** | **Audio Device Discovery & Diagnostics** | *Ready (Next)* | CPAL integration, host/device enumeration, format querying, diagnostic CLI subcommands. |
| **SONAR-S3** | **Audio Decoding Engine** | *Planned* | Symphonia integration, multi-format decoder (WAV, MP3, FLAC), resilient stream reader. |
| **SONAR-S4** | **Playback Engine** | *Planned* | Ringbuffer / bounded PCM audio pipeline, real-time output stream callback, sample rate conversion. |
| **SONAR-S5** | **Playback Controls & Reliability** | *Planned* | Transport controls (play/pause/seek/stop), volume curves, dynamic queue management, underrun recovery. |
| **SONAR-S6** | **Real-Time Audio Intelligence** | *Planned* | Lock-free spectrum extraction, RustFFT integration, frequency band binning, metric computation. |
| **SONAR-S7** | **Matrix Terminal Experience** | *Planned* | Ratatui + Crossterm interface, responsive layouts, spectrum visualizer widget, keybinding engine. |
| **SONAR-S8** | **Library, Performance & Release** | *Planned* | Tag/metadata scanning, search indexing, memory/latency profiling, Windows single-binary release. |

---

## Sprint Governance Rules

1. **Incremental Dependency Introduction:** Dependencies are introduced only in the sprint that requires them.
2. **Strict Verification Gates:** No sprint transitions to completed until all verification checks pass with zero warnings.
3. **Safety & Zero Allocations in Real-Time Paths:** Audio callbacks must remain strictly non-blocking and allocation-free.