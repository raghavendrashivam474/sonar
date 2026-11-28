# SONAR S6.0.1 — Documentation Gap & Architecture Reconciliation Report

* **Sprint ID:** S6.0.1
* **Audit Baseline Commit:** `1e284cc6e2c94515597f477f11c7054f00017249` (`v-0.0.5`)
* **Scope:** `README.md`, `ROADMAP.md`, `src/lib.rs`, `docs/architecture/ARCHITECTURE.md`, and `docs/decisions/`

---

## 1. Documentation Reconciliation Matrix

| Document Path | Documented Status / Baseline | Actual Verified System State | Discrepancy Classification | Required Action |
| :--- | :--- | :--- | :--- | :--- |
| `README.md` | `"Current Sprint Baseline: SONAR-S4 (Realtime Playback & Terminal Experience Operational)"` | System is tagged at `v-0.0.5` with S5 research fully merged. | Stale Baseline Header | Retain for S6.0.1 audit; update in S6.0.2 to reflect S5 completion and S6 cross-platform scope. |
| `ROADMAP.md` | Milestone schedule marks S1 and S2 as `[x]`, while S3, S4, S5, and S6 are marked `[ ]` (uncompleted). | S3 (Decoding), S4 (Realtime Playback, TUI, FFT), and S5 (Hybrid Architecture Investigation) are completed and committed. | Severe Historical Drift (3 Sprints behind) | Reconcile in S6.0.2: Mark S3, S4, S5 as complete; align S6 milestone with Flutter + Shared Rust Core strategy. |
| `src/lib.rs` | `pub const SPRINT_ID: &str = "SONAR-S4";` Documentation comments describe S1, S2, and S3 only. | Engine is at `v-0.0.5` with full S4 real-time audio playback operational. | Stale Library Constant & Docstring | Update `SPRINT_ID` to `"SONAR-S6.0"` during S6.0.2 contracts finalization. |
| `docs/architecture/ARCHITECTURE.md` | Describes only 3 subsystems: `cli`, `diagnostics`, `audio`. Lists S3 decoder, S4 playback, S5 FFT, and S6 TUI under `"4. Planned Subsystems"`. | All 9 modules are implemented, tested, and active in `src/` (5,313 LOC). | Outdated Architecture Spec (Frozen at S2) | Authoritative rewrite of `ARCHITECTURE.md` in S6.0.2 incorporating the verified multi-tier pipeline and target hybrid architecture. |
| `docs/decisions/ADR-0001 to 0005` | Architectural decisions covering S1 foundation, S2 diagnostics, S3 decoding, S4 playback, S5 TUI. | Accurately reflect implemented subsystems. Casing inconsistent (`ADR-0001` lowercase vs `ADR-0004` uppercase). | Minor Formatting Drift | Retain historical ADRs intact. Standardize future naming on uppercase `ADR-000X`. |
| `docs/decisions/ADR-0006` | Status: Proposed (for S6 implementation). Proposes in-crate layered architecture (`src/app/`, `src/provider/`, `src/domain/`). | Validated by S6.0.1 audit as the correct direction for Flutter Rust Bridge integration. | Verified Direction | Confirm and formally accept with cross-platform Flutter/Android amendments in S6.0.2. |

---

## 2. Detailed Root Metadata Inconsistencies

### 2.1 `ROADMAP.md` Drift Analysis

The tracked `ROADMAP.md` currently reads:

```markdown
- [x] Sprint S1 — Project Bootstrap & Engineering Foundation
- [x] Sprint S2 — Audio Device Discovery & Diagnostics
- [ ] Sprint S3 — Audio File Decoding & Stream Buffer Architecture
- [ ] Sprint S4 — Real-Time Playback Engine & Transport Controls
- [ ] Sprint S5 — Real-Time FFT Spectral Analysis
- [ ] Sprint S6 — Terminal User Interface (TUI)

```

**Audit Finding:** S3, S4, and S5 have already been executed. S4 delivered both the real-time audio playback engine **AND** the terminal UI with live FFT spectrum visualizer. S5 delivered the legal, reference project, and hybrid architecture foundation. This roadmap represents a 3-sprint documentation lag.

### 2.2 `ARCHITECTURE.md` Architectural Vacuum

Section 2 of `ARCHITECTURE.md` represents the system as a simple 3-box vertical stack:

`CLI -> Diagnostics -> Audio Subsystem (CPAL) -> WASAPI`

It does not mention `PlaybackController`, `DecoderWorker`, `PcmAdapter`, `RingBuffer`, or `SpectrumAnalyzer`. A developer joining the project reading only `ARCHITECTURE.md` would not know that SONAR is capable of decoding or playing audio files.

---

## 3. Recommended Reconciliation Policy (for S6.0.2)

* **Strict Preservation of Historical Sprint Reports:** Do not modify `docs/development/s1/` through `s5/`. These are completed engineering records.
* **Reconciliation During S6.0.2:** Update `ROADMAP.md`, `README.md`, `src/lib.rs`, and `docs/architecture/ARCHITECTURE.md` as part of the formal S6.0.2 contract baseline commit.

```