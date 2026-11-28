# ADR-0003: Audio Decoding Subsystem and PCM Pipeline via Symphonia

## Status

ACCEPTED

## Date

2026-11-27

## Context

Sprints S1 (engineering foundation) and S2 (audio device discovery) established
SONAR's package structure, verification pipeline, and hardware discovery layer
(CPAL over WASAPI). S2 answers: *what output hardware exists and what does it
support?* It does not produce audio data.

Sprint S3 must answer: *can SONAR turn a local audio file into decoded PCM?*

S3 requirements from the sprint brief:

1. Support WAV (PCM), MP3, FLAC, and OGG/Vorbis as initial formats.
2. Decode incrementally - memory must not grow with total track duration.
3. Expose decoded audio through an application-owned PCM representation.
4. Keep the decoding library strictly isolated: no third-party types may leak
   into the CLI, diagnostics, or future playback code.
5. Fail gracefully on empty, missing, unsupported, malformed, and truncated
   files. Malformed input must never panic the application.
6. Preserve all S1/S2 behavior, tests, and exit-code semantics.

## Problem Statement

S4 (playback) and S5 (FFT analysis) need a stable, format-independent stream of
PCM samples. If either subsystem depends directly on a decoding library's
types, every decoder upgrade or format addition becomes a cross-cutting change.
The decoding subsystem must therefore define a boundary contract: decoded audio
enters the rest of SONAR only as SONAR-owned types.

The boundary must also be *incremental*: a three-hour FLAC file must decode
through the same interface as a three-second WAV file without materializing
the entire decoded signal in memory.

## Considered Alternatives

### Dependency Selection

| Option | Assessment |
|---|---|
| **Symphonia 0.5.4 (selected)** | Pure-Rust demuxers/decoders, no C bindings, packet-level streaming API, `SampleBuffer<f32>` conversion, per-format feature flags. Proven API surface, Windows MSVC compatibility verified in this sprint's build and CI. |
| Symphonia 0.5.5 | Patch release in the 0.5 series. No S3-relevant changes identified that justify deviating from the locked 0.5.4 baseline for this sprint. |
| Symphonia 0.6.1 | Newer major release with API churn relative to the 0.5 series. Migration cost is not justified while S3's target API surface (`FormatReader`, `Decoder`, `SampleBuffer`) is fully served by 0.5.x. Deferred to a deliberate future upgrade review. |
| FFmpeg bindings | Rejected: C/C++ bindings, external SDK linking on Windows MSVC, unsafe code, heavyweight footprint. |
| Rodio / player crates | Rejected: opinionated playback stacks that couple decoding to output; violates the S3/S4 boundary. |

**Decision:** **Symphonia 0.5.4, exact-pinned**, with only the required container/codec features enabled:

```toml
[dependencies.symphonia]
version = "=0.5.4"
default-features = false
features = ["wav", "pcm", "mp3", "flac", "ogg", "vorbis"]

```

**Feature mapping** (Symphonia distinguishes container/demuxer features from codec features):

| Requirement | Feature | Kind |
| --- | --- | --- |
| WAV container | `wav` | Demuxer |
| PCM audio in WAV | `pcm` | Codec |
| MP3 | `mp3` | Demuxer + codec |
| FLAC | `flac` | Container + codec |
| OGG container | `ogg` | Demuxer |
| Vorbis audio in OGG | `vorbis` | Codec |

`isomp4`, `alac`, `aac`, `mkv`, and all other features remain disabled — no S3 requirement justifies them. The exact pin plus the committed `Cargo.lock` guarantees reproducible CI builds; version upgrades become deliberate, reviewed changes rather than incidental resolution drift.

### PCM Representation

| Option | Assessment |
| --- | --- |
| **Interleaved normalized `f32` (selected)** | Single canonical format for all sources; direct compatibility with CPAL `f32` output streams (S4) and windowed FFT input (S5); conversion performed once inside the decoder boundary via `SampleBuffer<f32>` with reusable internal allocation. |
| `f64` interleaved | Doubles memory and bandwidth; playback hardware and analysis windows do not require the precision. |
| Native per-codec sample formats | Leaks codec diversity into every consumer; each downstream subsystem would re-implement conversion. |

### Selected Decision

* **New subsystem boundary:** `src/decoder/`. Symphonia types never leave this module. The CLI, diagnostics, and future playback code see only `sonar::decoder` types.
* **Module layout:**
* `error.rs`: Application-owned `DecoderError`.
* `pcm.rs`: `PcmFormat`, `PcmChunk` (the PCM contract).
* `metadata.rs`: `ContainerType`, `CodecType`, `TrackInfo`, `AudioTags`, `AudioFileMetadata`.
* `source.rs`: File opening and media source abstraction (S3.3).
* `format.rs`: Container probing and track selection (S3.3).
* `stream.rs`: Incremental packet decoding (S3.4/S3.5).


* **PCM contract:** `PcmChunk` holds interleaved `f32` samples with the invariant `samples.len() == frames * channels`, validated at construction using overflow-checked arithmetic. Channel order is standard interleaved (stereo: `L, R, L, R, ...`). `start_frame` counts only successfully emitted frames — never encoded packet positions. All emitted samples must be finite. Samples are not clamped by the decoder; clipping policy belongs to the playback engine (S4). Source PCM is never silently modified to match output device capabilities — device adaptation is an S4 responsibility.
* **Incremental interface:** A decoder exposes `next_chunk() -> Result<Option<PcmChunk>, DecoderError>`:
* `Ok(Some(chunk))`: Data available.
* `Ok(None)`: Normal end of stream.
* `Err(e)`: Failure.
Normal EOF is never reported as an error.


* **Memory model:** Memory must not grow with total track duration. It is bounded by:
1. Symphonia's internal demuxer/decoder buffers,
2. The largest single decoded packet for the active codec, and
3. The application chunk policy — at most one decoded `PcmChunk` live per consumer at a time.
No universal packet-size assumption is made; large-file behavior is verified by test in S3.7.


* **Error model:** `DecoderError` distinguishes normal end of stream (not an error), recoverable packet errors (reported; continuation policy explicit), fatal decode errors, decoder reset requirements, and I/O errors. `UnexpectedEof` is reserved for premature termination and is never a substitute for normal EOF.
* **Track selection policy:** Deterministic: select the first track whose codec is supported by the enabled decoder set and whose stream parameters are valid. Files without a usable audio track produce `NoAudioTrack`.
* **Metadata honesty:** Duration, bit depth, channel layout, and tags are optional. Container-reported duration and decoded-frame-derived duration may differ (codec delay/padding); reported values never fabricate precision the source cannot guarantee.
* **CLI:** `sonar inspect <file>` and `sonar decode <file>` are added as diagnostics-only commands. Exit code `3` is introduced for decoder failures. Existing exit codes `0`/`1`/`2` keep their S2 meanings.

### Technical Rationale

* Symphonia's `FormatReader`/`Decoder` split maps directly onto SONAR's demux/decode separation and supports packet-at-a-time processing.
* `SampleBuffer<f32>` provides interleaved, normalized `f32` conversion with reusable internal allocation, matching the PCM contract without hand-rolled conversion bugs.
* Pure Rust with `default-features = false` keeps the transitive footprint small and avoids MSVC linking risk.
* The `src/decoder/` boundary mirrors the S2 pattern (CPAL isolated in `src/audio/`), giving the codebase one consistent isolation idiom.

### Consequences

#### Positive

* S4/S5 can be developed and tested against SONAR-owned PCM types with no decoder dependency.
* Decoder upgrades or replacement are contained to `src/decoder/`.
* Reproducible builds via exact version pin and committed lockfile.

#### Negative / Trade-offs

* Canonical `f32` means 24-bit sources are converted once inside the boundary (precision beyond `f32` is discarded — acceptable for playback and analysis).
* Symphonia 0.5.x is not the newest release line; a future migration to 0.6.x will require a reviewed pass over decoder internals only.
* Compressed-format test fixtures must be committed with documented provenance (small repository footprint cost).

### Risks and Mitigations

| Risk | Mitigation |
| --- | --- |
| Symphonia maintenance pace | Exact pin, isolated boundary; replacement cost is bounded to one module. |
| Codec edge cases (corrupt packets, mid-stream parameter changes) | Error model distinguishes recoverable vs. fatal; corrupted-data tests in S3.7. |
| Container duration vs. decoded duration mismatch | Metadata model marks duration optional and source-derived. |
| Large-file memory growth | Incremental chunk interface; S3.7 large-file verification. |

### Future Implications

* S4 will consume the incremental decoder interface and own resampling and sample-format conversion to the device configuration discovered in S2.
* S5 FFT will consume `PcmChunk` samples directly.
* Additional formats (AAC, ALAC, MP4) become feature-flag plus metadata-enum extensions, not architectural changes.

### Compliance and Verification

* `cargo fmt --check`, `cargo clippy --all-targets --all-features -- -D warnings`, `cargo test --all-targets`, `cargo build --release` on Windows x64 MSVC.
* Existing S1/S2 tests and CLI behavior verified unchanged after integration.
* Dependency footprint documented via `Cargo.lock` and `cargo tree`.

```