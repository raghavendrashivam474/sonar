# SONAR — S4 Initial Repository Audit

| Field | Value |
|---|---|
| Sprint | S4 — FIRST SOUND |
| Stage | S4.0 — Architecture & Playback Contracts |
| Author | Junior Developer (assigned) |
| Review authority | Senior Developer / Project Lead |
| Date | 2026-11-28 |
| Baseline | v-0.0.3 (commit 88ad4c7), branch `feature/s4-realtime-playback` |
| Status | Baseline verified GREEN — no blockers to S4.0 |

## 1. Baseline Verification Results (Section 5.3)

| Check | Command | Result |
|---|---|---|
| Working tree | `git status` | Clean; on `feature/s4-realtime-playback` from `main` @ 88ad4c7 (tag `v-0.0.3`) |
| Formatting | `cargo fmt --all -- --check` | PASS |
| Lints | `cargo clippy --all-targets --all-features -- -D warnings` | PASS (zero warnings) |
| Tests | `cargo test --all-targets` | PASS — 62/62 |
| Release build | `cargo build --release` | PASS |

Test breakdown (matches expected baseline of 62):

| Test binary | Count |
|---|---|
| `src/lib.rs` unit tests | 46 |
| `src/main.rs` unit tests | 1 |
| `tests/decoder_tests.rs` (integration) | 12 |
| `tests/diagnostics_tests.rs` (integration) | 3 |

Tags present: `v-0.0.1`, `v-0.0.2`, `v-0.0.3`. Remote `origin` points at the canonical SONAR repository; `main` and `origin/main` are both at 88ad4c7.

### 1.1 Discrepancies observed (documented, no action taken)

1. **Cargo package version vs release tag.** `Cargo.toml` declares `version = "0.1.0"` while the release tag is `v-0.0.3`. Per the sprint brief (Section 4.2) the package version must not be modified without senior approval. Recorded for review; not changed.
2. **Sprint identity string.** `src/lib.rs` advertises `SPRINT_ID = "SONAR-S3"` and a banner describing decoding as the operational status. S4 will require an update so `sonar version` reflects the playback engine. Additive change; flagged for approval.
3. **Planned `play` command conflicts with an existing test.** `src/cli/commands.rs` test `test_parse_unknown_argument_returns_error` asserts that the token `play` is rejected as an unknown command. S4 must introduce a real `play` command, which will break this test. Proposed resolution (requires senior approval, see Section 10): substitute a genuinely unknown token (e.g. `frobnicate`) in the test so its intent — unknown commands must error — remains fully intact. This accommodates a planned feature; it does not weaken coverage.

## 2. Existing Module Structure (as verified)

```text
sonar/
├── Cargo.toml # cpal 0.18.2, symphonia =0.5.4 (exact pin)
├── src/
│ ├── lib.rs # modules: audio, cli, decoder, diagnostics; SPRINT_ID, VERSION, banner()
│ ├── main.rs # entry point -> sonar::cli::run(&args) -> exit code
│ ├── audio/ # S2 — PROTECTED
│ │ ├── mod.rs # AudioError (module error boundary)
│ │ ├── host.rs # discover_hosts(), init_host(), init_default_host(), HostInfo, HostStatus
│ │ ├── device.rs # enumerate_output_devices(), get_default_output_device(), AudioDeviceInfo
│ │ └── config.rs # SampleFormatInfo, BufferSizeInfo, StreamConfigInfo, StreamConfigRangeInfo
│ ├── decoder/ # S3 — PROTECTED
│ │ ├── mod.rs # public re-exports; inspect_file(), open_decoder()
│ │ ├── error.rs # DecoderError (13 variants)
│ │ ├── pcm.rs # PcmChunk, PcmFormat (f32 interleaved)
│ │ ├── metadata.rs # AudioFileMetadata, AudioTags, TrackInfo, CodecType, ContainerType
│ │ ├── source.rs # file open + magic-byte container sniffing
│ │ ├── format.rs # probing, deterministic track selection, ProbedTrackSession
│ │ └── stream.rs # AudioDecoder trait, FileDecoder (incremental decoding)
│ ├── cli/ # S1 — PROTECTED (additive changes only)
│ │ └── commands.rs # CliCommand enum + parse_args + run dispatch + help text
│ └── diagnostics/
│ └── report.rs # pure formatting for devices / doctor output
└── tests/
├── decoder_tests.rs # 12 integration tests (fixtures + corruption cases)
└── diagnostics_tests.rs # 3 integration tests (report formatting)
```


## 3. Existing Public Interfaces Relevant to S4

### 3.1 Decoder (S3)

- `trait AudioDecoder`:
  - `fn format(&self) -> &PcmFormat`
  - `fn metadata(&self) -> &AudioFileMetadata`
  - `fn total_frames(&self) -> Option<u64>`
  - `fn next_chunk(&mut self) -> Result<Option<PcmChunk>, DecoderError>`
- `FileDecoder::open(&Path) -> Result<FileDecoder, DecoderError>`
- Convenience: `sonar::decoder::inspect_file(path)`, `sonar::decoder::open_decoder(path)`
- `PcmFormat { sample_rate: u32, channels: u16 }`
- `PcmChunk { format, samples: Vec<f32>, frames: usize, start_frame: u64 }` with invariants:
  - `samples.len() == frames * channels` (validated at construction; overflow-checked)
  - interleaved channel order (`[L, R, L, R, ...]` for stereo)
  - all samples finite (no NaN/Inf; enforced by the decoder)
  - `start_frame` counts only successfully emitted frames
- `AudioFileMetadata`: file path, container, `TrackInfo` (track index, codec, sample rate, channels, bit depth, channel-layout string), `AudioTags` (title/artist/album, all optional), `duration_seconds` and `total_frames` (both estimates).
- Supported codecs: PCM (S8..S32, U8..U32, F32/F64, A-law/mu-law), FLAC, MP1/MP2/MP3, Vorbis.

**Contracts S4 must honor (mandatory):**

- `next_chunk() == Ok(None)` is the single authoritative EOF signal. Metadata duration / `total_frames` must never be used as the playback termination condition (S3 finding: Vorbis metadata is unreliable for this).
- Clipping policy is explicitly delegated to the S4 playback engine by the `pcm.rs` module documentation — the output adapter must clamp or otherwise handle out-of-range samples deliberately.
- No Symphonia types cross the decoder boundary; the playback layer consumes only `PcmChunk`/`PcmFormat`/`AudioFileMetadata`.

### 3.2 Audio (S2)

- `init_default_host() -> cpal::Host`, `init_host(HostId)`, `discover_hosts()`
- `enumerate_output_devices(&Host) -> Result<Vec<AudioDeviceInfo>, AudioError>`
- `get_default_output_device() -> Result<Option<AudioDeviceInfo>, AudioError>`
- `StreamConfigRangeInfo` — supported configuration ranges per device, including an overall sample-rate range calculation usable for configuration selection.
- `SampleFormatInfo`, `BufferSizeInfo`, `StreamConfigInfo` — application-owned introspection types.
- `AudioError` — the existing error boundary for host/device work.

**What S2 does NOT provide (confirmed by inspection):** stream construction, output callbacks, output stream lifecycle, volume, or any playback capability. S2 is strictly discovery and diagnostics. S4.2 must build output on top of these APIs without duplicating discovery.

### 3.3 CLI (S1)

- `sonar::cli::run(&args)` — parses and dispatches; `main.rs` converts the returned code to `ExitCode`.
- `CliCommand` variants: `Help`, `Devices { verbose }`, `Doctor`, `Inspect { file_path }`, `Decode { file_path }`, `Version`.
- `play` does not exist today and is explicitly rejected as an unknown command (with test coverage asserting that behaviour — see Section 1.1, item 3).

### 3.4 Diagnostics

- `diagnostics::report` — pure formatting functions for `devices`/`doctor`; hardware-independent and unit-tested. No interaction with S4 other than reuse of formatting conventions.

## 4. Dependency Inventory

| Dependency | Constraint | Purpose | S4 relevance |
|---|---|---|---|
| `cpal` | 0.18.2 (range) | Host/device abstraction over WASAPI | Output stream creation (S4.2) |
| `symphonia` | `=0.5.4` (exact pin) | Demuxing and decoding | Consumed only inside `decoder/` |

No TUI, FFT, ring-buffer, or resampling dependencies exist. Every S4 addition must be justified per Section 17 of the brief and recorded in an ADR. No existing dependency may be upgraded without justification.

## 5. Available Audio Output Functionality (Summary)

Host initialization, output-device enumeration, default-device resolution, and supported-configuration inspection are fully available and tested. Realtime output does not exist. The S4.2 output engine can be built **entirely on top of** existing S2 APIs — no second discovery subsystem is needed.

## 6. Decoder-to-Playback Integration Opportunities

1. **Worker-ready design.** `FileDecoder` is application-owned (no Symphonia leakage), so a dedicated decoder worker thread can own it without any decoder changes.
2. **Test seams.** `AudioDecoder` is a trait; the playback pipeline can be tested against synthetic decoders (scripted chunk sequences, injected errors, EOF timing) with zero file I/O or hardware.
3. **Canonical PCM representation.** All decoder output is f32 interleaved with `start_frame` bookkeeping, so the pipeline can standardize on one format and adapt only at the output boundary.
4. **Progress and elapsed time.** `start_frame` (cumulative emitted frames) plus `sample_rate` yields deterministic playback position; duration for the progress bar comes from metadata and is display-only.
5. **Track panel data.** `AudioTags` + `TrackInfo` supply title, artist, album, codec, sample rate, channels — exactly the NOW PLAYING panel inputs.
6. **Configuration matching.** `StreamConfigRangeInfo` sample-rate ranges make it possible to select a device configuration matching the decoder's rate, deferring a resampler (see Section 10).

## 7. Missing Playback Capabilities (Gap Analysis)

1. Playback state machine (Empty/Loading/Ready/Playing/Paused/Stopped/Completed/Error) — none exists.
2. Playback command and event model; playback controller — none.
3. Decoder worker thread producing PCM chunks off the audio thread — none (decoding is currently synchronous inside CLI commands).
4. PCM adaptation layer: channel mapping (mono-to-stereo / stereo-to-mono), sample-format conversion for the device, sample-rate matching policy — none.
5. Bounded SPSC ring buffer with tested underrun/backpressure behaviour — none.
6. CPAL output stream, real-time callback, and stream lifecycle — none (S2 stops at introspection).
7. Volume control — none.
8. Lifecycle/shutdown coordination (worker + stream teardown without deadlock) — none.
9. EOF-to-Completed transition and end-of-stream UX — none.
10. Output-error boundary (device failure reported without crashing) — partial (`AudioError` covers discovery only).
11. Visualization: analysis tap off the PCM path, FFT worker, spectrum state — none.
12. Terminal UI: rendering, input, resize, restoration — none (current interface is one-shot CLI printing).
13. `play` CLI entry point / interactive player mode — none.
14. Audible deterministic MP3 fixture — the current MP3 fixture is silent; audible verification requires a replacement or supplementary asset (S4.7, documented provenance).

## 8. Proposed Additions (subject to architecture approval)

Proposed new modules (aligned with the brief's Section 16; created stage-by-stage, never as empty placeholders):

```text
src/
├── playback/ # state, command, event, controller, worker, lifecycle
├── pipeline/ # PCM adapter, bounded SPSC ring buffer
├── output/ # CPAL stream construction + output error boundary
├── visualization/ # analyzer (FFT worker), spectrum model
└── tui/ # app state, event loop, layout, widgets, theme
```

Dependency candidates (final decisions recorded in ADRs):

| Requirement | Candidate | Evaluation note |
|---|---|---|
| Terminal rendering | ratatui | Evaluate together with crossterm; check version compatibility |
| Terminal input | crossterm | Typically paired with ratatui |
| FFT | rustfft | Runs only in the visualization worker, never the audio callback |
| Ring buffer | rtrb / ringbuf / custom | Real-time-safe bounded SPSC; decision in ADR-0004 |
| Resampling | none initially | Policy: match device configuration to decoder rate; document as limitation |

Additive CLI: `sonar play <FILE>` entering the interactive player; existing commands and behaviour unchanged.

## 9. Existing Modules That Must Remain Untouched

- `src/audio/**` — consumed read-only by S4.2 (device selection, config inspection).
- `src/decoder/**` — consumed read-only by the S4 decoder worker.
- `src/diagnostics/**` — unchanged.
- `tests/**` — unchanged (except the single approved token substitution in the `cli/commands.rs` unknown-command test, if approved per Section 10).
- `docs/decisions/ADR-0001`, `ADR-0002`, `ADR-0003` — preserved; S4 decisions go in new ADRs.
- `Cargo.toml` dependency versions — no upgrades without justification and approval.

## 10. Items Requiring Senior Decision Before Implementation

1. `play` command vs. existing unknown-command test — proposed token substitution in the test example (Section 1.1, item 3).
2. `SPRINT_ID` / banner update to reflect S4 — additive string change in `lib.rs`.
3. Cargo package version (`0.1.0`) vs release tag (`v-0.0.3`) — reconcile at release time only, with approval.
4. Ring-buffer strategy: maintained crate vs custom implementation — resolved in ADR-0004.
5. TUI stack selection — resolved in ADR-0005.
6. Sample-rate policy for v-0.0.4: match device config to decoder rate and defer resampling — resolved in ADR-0004.

## 11. Referenced Existing Documentation

- docs/architecture/ARCHITECTURE.md
- docs/decisions/ADR-0001-initial-architecture.md
- docs/decisions/ADR-0002-audio-device-discovery.md
- docs/decisions/ADR-0003-audio-decoding-and-pcm-pipeline.md
- docs/development/DEVELOPMENT.md
- docs/development/S1-ENGINEERING-REPORT.md
- docs/development/S1-post_completion_report.md
- docs/development/S2-ENGINEERING-REPORT.md
- docs/development/S2-post_completion_report.md
- docs/development/S3.7-R-FIXTURE-REPORT.md
- docs/development/S3.7-R-INITIAL-REPRODUCTION.md
- docs/development/S3-ENGINEERING-REPORT.md
- docs/development/S3-post_completion_report.md

## 12. Conclusion

The v-0.0.3 baseline is verified green (62/62 tests, clean fmt/clippy, release build succeeds) on a clean working tree at the correct commit. The existing architecture provides every integration point S4 needs: a trait-based incremental decoder with an authoritative EOF contract, application-owned PCM and metadata models, and complete device discovery/config introspection. No existing subsystem needs modification for S4 to proceed. The three flagged items in Sections 1.1 and 10 require senior input but none block S4.0 documentation work.
