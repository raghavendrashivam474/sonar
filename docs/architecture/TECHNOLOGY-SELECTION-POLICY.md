# SONAR — Technology Selection Policy & Evaluation Framework

**Effective Sprint:** S6.0.2  
**Status:** Approved Policy  

---

## 1. Governing Principle

SONAR is **architecturally technology-agnostic**. No language, UI framework, or runtime owns the architecture. Every technology choice is an implementation detail bound to a specific subsystem boundary and evaluated against objective engineering criteria.

---

## 2. Ten-Factor Evaluation Matrix

Any new dependency, language runtime, or framework proposal must be evaluated against ten criteria:

1. **Performance & Real-Time Predictability:** Does it meet latency, memory, and jitter constraints? (e.g. zero GC pauses in audio paths).
2. **Portability:** Does it support target desktop (Windows, Linux, macOS) and mobile (Android) targets cleanly?
3. **Reliability & Memory Safety:** Does it prevent undefined behavior, data races, and crashes?
4. **Maintainability:** Is the code clear, testable, and aligned with team capabilities?
5. **Interoperability:** Can it communicate across boundaries (FFI, C-ABI, IPC) without excessive marshaling overhead?
6. **Ecosystem Maturity:** Are the libraries actively maintained, audited, and stable?
7. **Security:** Does it minimize attack surface, unsafe blocks, and supply-chain risk?
8. **Operational Complexity:** Does it complicate the build pipeline, cross-compilation, or packaging?
9. **Development Cost:** Does it accelerate or hinder feature delivery?
10. **Exit & Replacement Cost:** Because boundaries are strictly isolated, how easily can this technology be replaced if requirements change?

---

## 3. Approved Subsystem Technology Allocations

| Subsystem | Selected Technology | Justification | Replacement Boundary |
|---|---|---|---|
| **Audio Engine & DSP** | **Rust** (`cpal`, `symphonia`) | Zero-cost abstractions, no garbage collector, deterministic memory layout, lock-free atomics. | `AudioSink` & `AudioDecoder` traits |
| **Core Domain & Application** | **Rust** | Shared type-safe core usable across CLI, TUI, Desktop, and Android without duplicating business logic. | `PlaybackDataSource` & Application Facade |
| **Terminal UI** | **Rust** (`ratatui`, `crossterm`) | Zero-overhead native terminal rendering; gated behind Cargo features (`tui`). | `src/tui/` module boundary |
| **Cross-Platform GUI (Planned)** | **Flutter / Dart** (via FRB v2) | Single high-FPS declarative UI codebase for Desktop & Android; strict FFI boundary. | `BRIDGE-CONTRACT.md` DTOs |
| **Android OS Integration (Planned)** | **Kotlin** | Native first-class access to Android `MediaSession`, `AudioFocus`, and foreground services. | Platform Adapter Contract |
| **Local Persistence (Planned)** | **SQLite** (`rusqlite` bundled) | Embedded, ACID-compliant, zero-config relational + FTS5 indexing for local music libraries. | `PERSISTENCE-BOUNDARY.md` Repository traits |
