# ADR-0001: Initial Architecture & Package Structure

## Status
ACCEPTED

## Date
2026-11-27

## Context
SONAR is a new performance-oriented, keyboard-driven terminal music player being developed as an independent package inside the existing rust_playground monorepo. The monorepo contains multiple independent Rust packages without a top-level workspace.

We need to establish:
1. Package targets and organizational boundaries.
2. Development standards, licensing, and CI integration.
3. Dependency management policy for audio, FFT, and TUI components.

## Decision
1. **Package Layout:** Initialize sonar with dual [lib] and [[bin]] targets within rust_playground/sonar/.
2. **Zero-Dependency Foundation (S1):** For Sprint S1, no external audio/TUI crates are added. The foundation strictly uses Rust's standard library.
3. **Decoupled Architecture:** The system architecture documents a 3-way isolation model (Audio Output, Spectrum Analysis, Terminal UI) communicating via lock-free SPSC queues.
4. **Licensing:** Adopt the MIT license consistent with the parent monorepo.
5. **CI Automation:** Establish a scoped Windows CI workflow at .github/workflows/sonar-ci.yml targeting only changes inside sonar/ and the workflow file itself.

## Consequences
- **Positive:**
  - Fast compile and test cycles during early development.
  - No premature abstractions or empty placeholder files.
  - Complete isolation from other projects in rust_playground.
- **Negative / Risks:**
  - Audio crates (cpal, symphonia) will bring transitive dependencies starting in S2/S3, which will require careful feature selection.

## Revision Triggers
This decision will be revisited if:
- Shared monorepo workspace features are required across multiple packages.
- Platform support expands beyond Windows x64.