# SONAR — S3 Sprint Engineering Report: Audio File Decoding & PCM Pipeline

**Sprint:** S3 — Audio File Decoding & PCM Pipeline  
**Sub-sprint:** S3.7-R — Fixture Recovery & Reliability Verification  
**Repository:** https://github.com/raghavendrashivam474/sonar.git  
**Version:** 0.1.0 (Ready for S3 sign-off)  
**Date:** 2026-11-27  

---

## 1. Sprint Objective & Deliverables

Sprint S3 delivers a modular, hardware-independent audio demuxing, decoding, and PCM normalization pipeline built atop Symphonia (`=0.5.4`):
- **Container Demuxing & Probing:** Format detection (WAV, FLAC, MP3, OGG) via container sniffing and Symphonia format probe.
- **Track Selection Policy:** Deterministic selection of the first valid, supported audio track.
- **Incremental Streaming (`AudioDecoder`):** Memory-bounded packet-by-packet decoding into normalized 32-bit floating-point interleaved PCM chunks (`PcmChunk`), without accumulating whole files in RAM.
- **PCM Mathematical Invariants:** Verification of `samples.len() == frames * channels`, finite values (no NaNs or infinities), and sample values in $[-1.0, 1.0]$.
- **CLI Commands:**
  - `sonar inspect <path>`: Non-destructive metadata and container probing.
  - `sonar decode <path>`: Incremental stream decode with frame count, RMS, and peak amplitude computation.

---

## 2. Sub-sprint S3.7-R Recovery Summary

During initial verification, 2 of 10 integration tests failed:
1. `test_fixture_ogg_inspection`: Ogg page CRC mismatch.
2. `test_fixture_flac_inspection`: Unexpected EOF while probing container.

**Investigation & Fixes:**
- Handcrafted test stubs were replaced with deterministic, standard-compliant test assets generated via `tests/fixtures/generate_fixtures.py` (`libsndfile`).
- A latent dimensional bug in `src/decoder/stream.rs` (`SampleBuffer::capacity()` sample-vs-frame comparison) was discovered during OGG streaming and resolved.
- Additional negative test fixtures were introduced for truncated FLAC streams and corrupted Ogg page CRCs.

---

## 3. Test Verification & Code Quality Matrix

| Check | Result | Details |
|-------|--------|---------|
| `cargo fmt --all -- --check` | **PASSED** | 100% compliant with Rust formatting rules |
| `cargo clippy --all-targets --all-features -- -D warnings` | **PASSED** | Zero warnings |
| Unit Tests (`src/lib.rs`) | **46 / 46 PASSED** | Format, source, PCM, metadata, error modules |
| Binary Test (`src/main.rs`) | **1 / 1 PASSED** | CLI entrypoint validation |
| Decoder Integration Tests (`tests/decoder_tests.rs`) | **12 / 12 PASSED** | Multi-format inspection, streaming, and error paths |
| Diagnostics Tests (`tests/diagnostics_tests.rs`) | **3 / 3 PASSED** | S2 device and host diagnostics preservation |
| Release Build (`cargo build --release`) | **PASSED** | Optimized artifact produced cleanly |
| Total Tests | **62 / 62 PASSED** | 0 failed, 0 ignored |

---

## 4. Architectural Boundaries Preserved

- No CPAL or audio output code was modified.
- No FFT or Ratatui TUI code was added ahead of schedule.
- Symphonia dependencies are strictly internal to the `decoder` module; public APIs return only native SONAR types (`AudioFileMetadata`, `PcmChunk`, `PcmFormat`, `DecoderError`).
- Hardware output separation is maintained for Sprint S4 (Playback Engine).
