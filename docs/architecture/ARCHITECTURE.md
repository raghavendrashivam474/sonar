# SONAR — Architecture Specification & Technical Blueprint

**Current Baseline:** Sprint S6.0.2  
**Governing ADR:** ADR-0007  

---

## 1. System Overview

SONAR is a multi-surface, cross-platform audio engine and playback system engineered in Rust for modern operating systems (Windows, Linux, macOS, Android).

The architecture follows a strict, technology-agnostic six-subsystem taxonomy:

* **Domain Layer:** Invariant core music concepts (`Track`, `Playlist`, `Queue`, `PlaybackState`). Zero external dependencies.
* **Audio Engine:** Symphonia decoding, format adaptation (`PcmAdapter`), lock-free SPSC ring buffering, and real-time audio output (`CpalAudioSink`). Guaranteed zero dynamic heap allocations in callbacks.
* **Application Layer:** Unified facade coordinating playback workflows, queue management, provider resolution, and event broadcasting (`APPLICATION-CONTRACT.md`).
* **Infrastructure Layer:** Concrete persistence (SQLite with FTS5) and online music provider streaming (`PERSISTENCE-BOUNDARY.md`).
* **Platform Layer:** OS-specific lifecycle, `MediaSession`, `AudioFocus`, and background playback services (`PLATFORM-INTEGRATION-CONTRACT.md`).
* **Presentation Layer:** User-facing interfaces (Terminal UI via Ratatui, Desktop/Android GUI via Flutter Rust Bridge).

---

## 2. Architecture Specifications Index

* **Core Contracts & Guarantees:** `ARCHITECTURE-CONTRACTS.md`
* **Subsystem Component Boundaries:** `COMPONENT-BOUNDARIES.md`
* **Dependency Flow & Restrictions:** `DEPENDENCY-RULES.md`
* **Communication Taxonomy:** `COMMUNICATION-CONTRACTS.md`
* **Technology Evaluation Policy:** `TECHNOLOGY-SELECTION-POLICY.md`
* **Application Facade Contract:** `APPLICATION-CONTRACT.md`
* **Platform Adapter Contract:** `PLATFORM-INTEGRATION-CONTRACT.md`
* **Flutter Rust Bridge Contract:** `BRIDGE-CONTRACT.md`
* **DTO Specifications:** `DTO-SPECIFICATION.md`
* **Local Persistence Boundary:** `PERSISTENCE-BOUNDARY.md`