# SONAR S5 - Engineering Baseline Report

**Sprint:** S5 - Provider Feasibility & Hybrid Architecture Investigation
**Phase:** 0 - Repository Safety & Baseline Establishment
**Captured:** 2026-11-28 15:26 (local machine time)
**Baseline commit:** `99c54aacdcf1b594de906400286a27939ae97a47`

## 1. Purpose

Records the verified repository, toolchain, tag and validation state at the S5 baseline commit before any S5 work began, so that later S5 changes can be compared against a known-good starting point and pre-existing conditions are not misattributed as S5 regressions.

## 2. Repository & Git State

| Item | Value |
|---|---|
| Repository | https://github.com/raghavendrashivam474/sonar |
| Local working copy | C:\Users\ragha\rust_playground\sonar |
| Working branch | feature/s5-provider-feasibility-hybrid-architecture |
| Branch created from | main @ 99c54aa (clean tree, no uncommitted changes) |
| origin/main | 99c54aa - local main synchronised, no ahead/behind |
| Baseline commit | 99c54aacdcf1b594de906400286a27939ae97a47 (99c54aa) |
| Commit subject | docs(s4): organize sprint reports and complete s4 engineering documentation |

Identity verification performed before branching: HEAD = local `main` = `origin/main` = `merge-base(main, branch)` = `99c54aa...`. The working tree was clean before the branch was created; no existing changes were discarded or carried over.

## 3. Toolchain

| Component | Version |
|---|---|
| rustc | 1.97.1 (8bab26f4f 2026-07-14) |
| cargo | 1.97.1 (c980f4866 2026-06-30) |
| Platform | Windows 10/11 - PowerShell |

## 4. Release Tags

All recorded S1-S4 release tags were verified present locally as annotated tags:

| Tag | Tag object | Points to (peeled) | Published on origin |
|---|---|---|---|
| v-0.0.1 | daf72b6 | 90d43ca | Yes |
| v-0.0.2 | 01f50a1 | c1b85a7 | Yes |
| v-0.0.3 | 564a92d | 88ad4c7 | Yes |
| v-0.0.4 | e5dad11 | 99c54aa | **No** |

### 4.1 Tag Publication Discrepancy - recorded, not actioned

The local annotated tag `v-0.0.4` (tag object `e5dad112cd25b05fb67c6992f78021bf43e0014d`, peeling to commit `99c54aacdcf1b594de906400286a27939ae97a47` - the current baseline HEAD) is absent from `origin`; `git ls-remote --tags origin` lists only `v-0.0.1`-`v-0.0.3`. This confirms the recorded S4 handover note that remote publication of `v-0.0.4` was previously rejected.

Per the S5 brief (section 3.3), this is recorded only. The tag was not recreated, moved or force-pushed, and resolving its publication is outside S5 scope unless separately authorised.


### 4.2 GitHub Actions CI Toolchain Drift Note (Discovered in S4 Build #46127780190)
During S5 baseline audit, inspection of GitHub Actions CI run #46127780190 against commit 99c54aa revealed a CI build failure under -D warnings due to a newly promoted Clippy lint: clippy::chunks_exact_to_as_chunks at src/pipeline/adapter.rs:198:26 (src.chunks_exact(2)).
- **Remediation applied with owner approval:** Added #[allow(clippy::chunks_exact_to_as_chunks)] at the conversion site in dapter.rs to maintain multi-compiler CI compatibility without altering runtime audio logic.

## 5. Validation Baseline

All commands executed at the baseline commit on the S5 branch, before any S5 modification:

| Command | Result |
|---|---|
| `cargo fmt --all -- --check` | Exit 0 - no formatting drift |
| `cargo clippy --all-targets --all-features -- -D warnings` | Exit 0 - zero warnings |
| `cargo test --all-targets` | Exit 0 - 82 passed, 0 failed |
| `cargo build --release` | Exit 0 - sonar.exe produced |

### 5.1 Test Suite Breakdown

| Suite | Test binary | Passed | Failed |
|---|---|---|---|
| Library unit tests | src\lib.rs | 63 | 0 |
| Binary unit tests | src\main.rs | 1 | 0 |
| Integration: decoder | tests\decoder_tests.rs | 12 | 0 |
| Integration: diagnostics | tests\diagnostics_tests.rs | 3 | 0 |
| Integration: playback | tests\playback_tests.rs | 3 | 0 |
| **Total** | | **82** | **0** |

No ignored, measured or filtered-out tests were reported by any suite.

### 5.2 Release Build

| Item | Value |
|---|---|
| Artifact | C:\cargo-target\vinyasa\release\sonar.exe |
| Size | 2,244,608 bytes |
| Note | Cargo reported the release profile up to date (fingerprint cache hit); sources are unchanged since the v-0.0.4 commit, so the cached artifact corresponds to the baseline sources. |

## 6. Pre-existing Failures and Discrepancies

- **Validation failures:** none. All four gates pass at the baseline commit. Any failure observed later during S5 must be treated as S5-introduced until proven otherwise.
- **Known non-failure discrepancy:** the `v-0.0.4` remote publication gap (section 4.1).

## 7. Environment Notes

- **Cargo target directory:** builds resolve to `C:\cargo-target\vinyasa` (non-default `CARGO_TARGET_DIR`), which keeps the repository working tree free of build artifacts. All S5 validation runs must use the same target directory for like-for-like baseline comparison.
- **Automated vs. physical playback:** the automated suites exercise playback lifecycle against the mock sink. Physical audio output on a real device is not covered by automated tests and remains a manual validation step (S5 brief, section 14).
- **Preliminary module layout - preview only:** test identifiers reveal the module namespaces `audio::{config, device, host}`, `cli::commands`, `decoder::{error, metadata, pcm, source}`, `diagnostics`, `output::stream`, `pipeline::{adapter, ring_buffer}`, `playback::controller`, `visualization::analyzer` and `tui::app`. These paths are not assumed; they will be verified against the actual file tree in Phase 1 (S5_EXISTING_ARCHITECTURE_AUDIT.md).

## 8. Phase 0 Exit Criteria

| Criterion | Status |
|---|---|
| Current Git state recorded | Done (section 2) |
| Working branch created safely | Done (section 2) |
| Baseline commit recorded | Done (section 2) |
| Existing tags recorded | Done (section 4) |
| Rust/Cargo versions recorded | Done (section 3) |
| Existing tests and build executed | Done (section 5) |
| Baseline report created | Done (this document) |
| No existing project files modified | Done (only this new file was added) |