# S6.0.2 — Work Package 05 Deliverable: Application & Platform Integration Contracts

**Date:** 2026-11-28  
**Work Package:** WP-05 — Application & Platform Integration Contracts  
**Status:** COMPLETE & APPROVED  

---

## 1. Delivered Integration Architecture Specifications

| Document | Purpose | Location |
|---|---|---|
| **Application Contract** | Command/Query/Event taxonomy with explicit status labels | `docs/architecture/APPLICATION-CONTRACT.md` |
| **Platform Integration Contract** | Android AudioFocus/MediaSession and Desktop SMTC/MPRIS specs | `docs/architecture/PLATFORM-INTEGRATION-CONTRACT.md` |
| **Bridge Contract** | FRB v2 boundary isolation, update rates, and strict PCM prohibition | `docs/architecture/BRIDGE-CONTRACT.md` |
| **DTO Specification** | Canonical data transfer objects across FFI/Presentation boundaries | `docs/architecture/DTO-SPECIFICATION.md` |
| **Persistence Boundary** | SQLite architecture, FTS5 search, and real-time thread isolation | `docs/architecture/PERSISTENCE-BOUNDARY.md` |

---

## 2. Key Architectural Decisions Established

1. **Explicit Operation Status Matrix:** Categorizes engine capabilities cleanly between `EXISTING` (S4 single-file playback), `PROPOSED` (S6.1 queue/seek, S6.3 library search), and `DEFERRED` (cloud sync).
2. **Cardinal PCM Restriction:** Enforces that raw PCM buffers **never** cross Flutter Rust Bridge / FFI to prevent memory churn and protect real-time audio determinism.
3. **Android Lifecycle Contract:** Outlines clear responsibilities for AudioFocus negotiation, `BECOMING_NOISY` auto-pause, and foreground playback service for S6.6.
4. **Persistence Safety:** SQLite is confirmed as the persistence layer, strictly isolated behind repository traits with zero execution on real-time audio paths.
