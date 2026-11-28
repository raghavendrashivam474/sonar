# ADR-0007: Technology-Agnostic Architecture Contracts, Feature Gating, and Subsystem Boundaries

- **Status:** Accepted
- **Date:** 2026-11-28
- **Sprint:** S6.0.2 — Architecture Contract Finalization & Core Engine Hardening
- **Deciders:** Engineering Team / Lead Architect
- **Supersedes / Refines:** Refines `ADR-0006` (which remains preserved in `Proposed` status as historical record from S5)

---

## 1. Context & Problem Statement

During Sprint S5, `ADR-0006` proposed an in-crate layered architecture introducing `src/app/`, `src/provider/`, and `tokio` for online music providers. Subsequently, Sprint S6.0.1 performed a comprehensive system audit to evaluate evolving SONAR into a cross-platform ecosystem supporting Terminal (CLI/TUI), Desktop, and Android surfaces.

The S6.0.1 audit identified several concrete architectural and engineering requirements that must be established before building domain queues or multi-surface integrations:
1. **ADR-0006 Reconciliation:** `ADR-0006` was recorded as `Proposed` and assumed immediate `tokio` adoption and specific module paths before establishing formal cross-platform bridge, persistence, and feature-gating contracts.
2. **Terminal Coupling:** `Cargo.toml` unconditionally compiles `ratatui` and `crossterm`, forcing terminal dependencies into future non-terminal/mobile builds.
3. **Real-Time Callback Hardening:** `CpalAudioSink` contained a dynamic `scratch.resize(...)` call inside the `I16`/`U16` fallback audio callbacks and direct `eprintln!` calls in engine threads.
4. **Technology-Agnostic Boundaries:** The architecture must explicitly separate Domain, Audio Engine, Application, Infrastructure, Platform, and Presentation responsibilities so neither Flutter, Rust, Kotlin, nor SQLite leaks across subsystem boundaries.

---

## 2. Decision Outcome

1. **Preserve Historical ADRs:** `ADR-0001` through `ADR-0006` are preserved unmodified. `ADR-0006` remains a historical record of the S5 investigation, while this ADR (`ADR-0007`) governs the approved S6 architecture contracts.
2. **Enforce Six Subsystem Boundaries:** Establish formal contracts in `docs/architecture/` for Domain, Audio Engine, Application, Infrastructure, Platform, and Presentation layers.
3. **Introduce Cargo Feature Gating:** Gate `cli` and `tui` modules and dependencies (`ratatui`, `crossterm`) behind Cargo features (`default = ["cli", "tui"]`), enabling headless/library builds (`--no-default-features` or `--features flutter`) without breaking existing CLI/TUI workflows.
4. **Harden Real-Time Audio Path:** Eliminate dynamic `Vec::resize` from `CpalAudioSink` `I16`/`U16` callbacks by preallocating fixed-capacity scratch buffers and processing samples in bounded chunks.
5. **Structured Non-Blocking Diagnostics:** Replace raw `eprintln!` calls in engine worker/stream threads with structured diagnostics that never block the real-time audio callback.
6. **Strict Bridge & Persistence Rules:** Raw PCM audio buffers must never cross FFI/application bridges (such as Flutter Rust Bridge). Database operations (SQLite) must never execute on real-time audio threads.

---

## 3. Consequences

- **Positive:** Preserves 100% of existing S1–S4 functionality and all 82 baseline tests while making the Rust core compilable as a clean library without terminal dependencies.
- **Positive:** Eliminates heap allocation jitter on fallback `I16`/`U16` CPAL audio paths.
- **Positive:** Provides an unambiguous contract for S6.1 (Domain Models & Queue Foundation) and S6.2 (Shared Application Core).
