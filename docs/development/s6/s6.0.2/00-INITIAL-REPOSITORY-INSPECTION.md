# S6.0.2 — Initial Repository Inspection Report

**Date:** 2026-11-28
**Sprint:** S6.0.2 (Architecture Contract Finalization & Core Engine Hardening)
**Branch:** `sprint/s6.0.2` (created from `main`)
**Baseline Release Tag:** `v-0.0.6.0.1`
**Baseline HEAD Commit:** `5164a99775a6a28be19996c29d91eda476a91d1c`
**Working Tree State:** Clean at baseline verification (Stage 0, before any sprint artifact). This report is the first untracked sprint artifact.

---

## 1. Verification Environment

All checks executed locally on the sprint branch at baseline commit `5164a99`.
Custom build target directory observed: `C:\cargo-target\vinyasa` (local environment setting; not repository configuration).

## 2. Executed Baseline Verification Matrix

| Check | Command | Result | Evidence |
|---|---|---|---|
| Formatting | `cargo fmt --check` | **PASS** | No output (zero diffs) |
| Lint | `cargo clippy --all-targets --all-features -- -D warnings` | **PASS** | Finished, 0 warnings |
| Tests | `cargo test` | **PASS — 82/82** | 63 lib + 1 bin + 12 decoder + 3 diagnostics + 3 playback + 0 doc-tests |
| Release build | `cargo build --release` | **PASS** | Exit 0 (x86_64-pc-windows-msvc) |

All commands were executed during this inspection, not inherited from S6.0.1 sign-off.

## 3. Source File Census (independently verified)

- `src/` — 36 `.rs` files
- `tests/` — 3 `.rs` files (`decoder_tests.rs`, `diagnostics_tests.rs`, `playback_tests.rs`)
- **Total: 39** — matches the S6.0.1 reported baseline.

## 4. Module Inventory & Responsibilities

| Module | Responsibility | Key Types / Functions |
|---|---|---|
| `audio` | Host & device discovery, config probing | `init_default_host`, `AudioHostInfo`, `AudioDeviceInfo` |
| `decoder` | Symphonia demux/decode, metadata | `FileDecoder`, `AudioDecoder`, `PcmChunk`, `PcmFormat` |
| `pipeline` | Resampling, channel adaptation, SPSC buffering | `PcmAdapter`, `new_spsc_buffer`, `PcmProducer`, `PcmConsumer` |
| `output` | CPAL/WASAPI stream & real-time callback | `CpalAudioSink`, `AudioSink`, `SharedAudioControls` |
| `playback` | Worker thread, state machine, orchestration | `PlaybackController`, `DecoderWorker`, `PlaybackState`, `PlaybackSnapshot`, `PlaybackCommand` |
| `visualization` | FFT spectrum analysis | `SpectrumAnalyzer` |
| `tui` | Ratatui terminal UI | `run_app` |
| `cli` | CLI parsing & dispatch | `CliCommand`, `execute_command` |
| `diagnostics` | Audio subsystem health reports | `inspect_audio_system` |

## 5. Dependency Baseline

| Dependency | Version | Notes |
|---|---|---|
| `cpal` | 0.18.2 | Audio output (WASAPI default) |
| `crossterm` | 0.28 | Terminal interaction |
| `ratatui` | 0.29 | Terminal UI |
| `symphonia` | `=0.5.4` (pinned) | `default-features = false`; features: `wav`, `pcm`, `mp3`, `flac`, `ogg`, `vorbis` |

No `[features]` section exists — the dependency set is completely flat. WP-02 starts from zero.

## 6. Findings

### 6.1 Real-Time Callback Allocation (WP-03 target)
- `src/output/stream.rs:150-185`: I16/U16 fallback callbacks allocate a `Vec<f32>` scratch outside the closure but call `scratch.resize(data.len(), 0.0)` inside the callback on first invocation and on any buffer-size change.
- The F32 path (preferred by `select_best_config` priority 1) is already allocation-free; I16/U16 paths are reachable via priorities 3–4 (any-format match / clamped fallback).
- Planned fix: preallocate fixed-capacity scratch before `build_output_stream`; process oversized callbacks via `data.chunks_mut(scratch.len())` — zero allocation, no truncation, unchanged semantics.

### 6.2 Diagnostic Output Census (WP-04 target)
- Engine-side (S6.0.1-confirmed, in scope): `src/output/stream.rs:136` (CPAL `err_fn`, audio thread) and `src/playback/worker.rs:107` (decoder worker thread).
- CLI-side (9 sites in `src/cli/commands.rs` + `src/cli/mod.rs`): intentional user-facing UX with exit codes — **out of WP-04 scope**.

### 6.3 ADR-0006 Status (WP-01.5)
- Actual status: **"Proposed (for S6 implementation)"** — not accepted. It proposes `src/app/`, `src/provider/`, `src/stream/` and a `tokio` dependency.
- Action: preserve ADR-0006 untouched; S6.0.2 decisions will be recorded in a new ADR-0007.

### 6.4 Dead API: `create_ring_buffer` (new finding)
- `ring_buffer.rs:121` `create_ring_buffer` is re-exported (`pipeline/mod.rs:11`) but has **zero call sites** in `src/` or `tests/` beyond the re-export and definition.
- Worse, its returned `Arc<RingBufferMetrics>` (`metrics_snapshot_handle`, line 224) is a disconnected always-zero snapshot — a latent trap if ever used.
- The live constructor is `new_spsc_buffer` (used by `PlaybackController`).
- Action: **documented only** — no removal in S6.0.2 (preservation rules). Flagged as a deprecation candidate for a future sprint via ADR proposal.

### 6.5 Stale Sprint Identifier (WP-06 target)
- `src/lib.rs`: `SPRINT_ID = "SONAR-S4"` — outdated relative to actual sprint progression. To be corrected in WP-06 documentation alignment.

## 7. Files Inspected

- `Cargo.toml`, `src/lib.rs`, `src/main.rs`
- `src/output/mod.rs`, `src/output/stream.rs`
- `src/playback/mod.rs`, `src/playback/command.rs`, `src/playback/state.rs`, `src/playback/controller.rs`, `src/playback/worker.rs`
- `src/pipeline/mod.rs`, `src/pipeline/ring_buffer.rs`
- `src/cli/mod.rs`, `src/cli/commands.rs`
- `docs/decisions/ADR-0006-APPLICATION-LAYER-AND-PROVIDER-BOUNDARY.md`
- Full repository tree enumeration (`src/`, `docs/`, `tests/`)

## 8. Differences vs. Handoff Assumptions

| Handoff assumption | Actual repository |
|---|---|
| Sprint docs at `docs/sprints/S6.0.2/` | Repo convention is `docs/development/s6/s6.0.2/` (lowercase, existing `s6.0.1` sibling). **Repo convention adopted.** |
| "39 Rust files" | Verified: 36 in `src/` + 3 in `tests/` = 39. Handoff did not distinguish src vs tests. |
| "2 direct eprintln! calls" | 2 engine-side confirmed; 9 additional CLI-side exist and are intentional UX. |
| P0 file list (e.g. `src/playback/worker.rs`) | All paths valid; playback module also contains `command.rs`/`state.rs`/`controller.rs` not itemized in the handoff. |
| ADR-0006 status ambiguous | Confirmed: status is "Proposed (for S6 implementation)". |

## 9. Known Risks

1. I16/U16 callback allocation (6.1) — WP-03 will resolve.
2. `eprintln!` on the audio thread via CPAL `err_fn` (6.2) — WP-04 will resolve with a non-blocking mechanism.
3. `create_ring_buffer` dead API with misleading metrics handle (6.4) — documented, deferred.
4. No feature gating (6.5 flat deps) — WP-02 will introduce; default behavior must remain unchanged.
5. Playback engine supports single-file `Load(PathBuf)` only — `Seek`/queue operations are **not implemented** and must be labeled Proposed in WP-05 contracts.

## 10. Conclusion

Baseline verified end-to-end against actual repository state. All S6.0.1 reported claims (82 tests, 39 files, 2 engine eprintln, 0 unsafe) were independently confirmed. Work packages are cleared to proceed in sequence: WP-01 first.
