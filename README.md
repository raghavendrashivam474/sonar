# SONAR

**A performance-oriented, keyboard-driven terminal music player.**

SONAR is engineered in Rust for modern platforms, prioritizing low latency, minimal resource utilization, pristine audio playback, and responsive terminal-based spectral visualizations.

---

## Current Status: Sprint S3 (Audio File Decoding & PCM Pipeline)

Sprint S3 is functionally complete and pending formal sign-off. All four target formats — WAV/PCM, FLAC, MP3, and OGG/Vorbis — inspect and decode incrementally into normalized 32-bit floating-point interleaved PCM (`PcmChunk`), chunk-by-chunk without full-file memory accumulation.

The entire pipeline is verified by 62 passing tests with zero Clippy warnings, clean formatting, and a successful release build. Sprints S1 and S2 remain complete and tagged (`v-0.0.1`, `v-0.0.2`).

### Sprint Roadmap

| Sprint | Scope | Key Capabilities | Status |
| :--- | :--- | :--- | :--- |
| **S1** | Project Foundation & Quality Gates | Workspace setup, CI pipeline, CLI skeleton | Complete (`v-0.0.1`) |
| **S2** | Audio Subsystem Discovery & Diagnostics | CPAL backend, WASAPI device enumeration, capability inspection | Complete (`v-0.0.2`) |
| **S3** | Audio File Decoding & PCM Pipeline | Symphonia demuxing, PCM normalization, streaming decoder | Complete — Pending Sign-off |
| **S4** | Realtime Playback Engine | Ring buffer, CPAL output stream, playback controls | Next |
| **S5** | Audio Visualizer & Spectral Engine | Windowing, FFT pipeline, frequency binning | Planned |
| **S6** | Terminal User Interface (TUI) | Ratatui frontend, keyboard event loop, spectrum display | Planned |

---

## Supported Commands

- `sonar devices`: List all discovered audio output endpoints and identify the system default device.
- `sonar devices --verbose`: Full technical capability inspection (sample formats, rates from 8 kHz to 384 kHz, and buffer sizes).
- `sonar doctor`: Audio subsystem diagnostic health check and host status report.
- `sonar inspect <FILE>`: Inspect container, codec, stream parameters, duration, and metadata tags without full decoding.
- `sonar decode <FILE>`: Incrementally decode the audio stream into PCM chunks and report real-time audio statistics (frames, chunks, peak amplitude, RMS).

---

## Supported Audio Formats

| Container | Codec | Channel Configs | Sample Rates | Pipeline Status |
| :--- | :--- | :--- | :--- | :--- |
| **WAV** | Linear PCM (8/16/24/32-bit, F32) | Mono, Stereo | 8 kHz – 192 kHz | Container Probing + Incremental Stream Decode |
| **FLAC** | FLAC Lossless | Mono, Stereo | 8 kHz – 192 kHz | Container Probing + Incremental Stream Decode |
| **MP3** | MPEG-1/2 Audio Layer III | Mono, Stereo | 32 kHz – 48 kHz | Stream Probing + Incremental Stream Decode |
| **OGG** | Vorbis | Mono, Stereo | 8 kHz – 192 kHz | Container Probing + Incremental Stream Decode |

Malformed input (truncated headers, corrupted Ogg page CRCs, garbage bytes, empty or missing files) is cleanly rejected with structured, classified error types (`DecoderError`).

---

## CLI Demonstrations

### 1. Subsystem Diagnostics (`sonar doctor`)

```text
========================================
SONAR AUDIO SYSTEM DIAGNOSTICS
========================================
SYSTEM
  Platform:       windows
  Architecture:   x86_64
  Audio Backend:  WASAPI
HOST INFORMATION
  Default Host:   WASAPI
  Available Hosts: 1
  [WASAPI] Status: AVAILABLE
OUTPUT DEVICES
  Total Devices:  2
  Default Device: Headphones (Mivi DuoPods i7)
DEVICE CAPABILITIES
  Device:         Headphones (Mivi DuoPods i7)
  Channels:       2
  Sample Formats: F32
  Default Rate:   48000 Hz
  Rate Range:     8000 - 384000 Hz
DIAGNOSTIC SUMMARY
  Host Status:    AVAILABLE
  Output Status:  AVAILABLE
  Configuration:  INSPECTED
  Warnings:       0
========================================
SONAR AUDIO DIAGNOSTICS COMPLETE

```

### 2. Audio Stream Decoding (`sonar decode`)

```text
$ cargo run --release -- decode tests/fixtures/sample.ogg
SONAR — Audio Decoding
========================================
File:            tests/fixtures/sample.ogg
Codec:           Vorbis
Sample Rate:     44100 Hz
Channels:        2
Decoding Summary:
  Status:          Complete (EOF reached)
  Decoded Frames:  11840
  Chunks:          12
  Duration:        0.27 seconds
Audio Statistics:
  Peak Amplitude:  0.5117
  RMS Level:       -9.26 dBFS
PCM Representation:
  Format:          F32 Interleaved
  Channels:        2
========================================
Result: Decoding successful.

```

---

## Building and Verification

### Prerequisites

* Modern Rust stable toolchain (MSVC on Windows x64 recommended).
* Optional: Python 3 with `soundfile` for regenerating test audio fixtures (`python tests/fixtures/generate_fixtures.py`).

### Verification Commands

```powershell
# Build debug binary
cargo build

# Run full project test suite (unit, binary, and integration tests)
cargo test --all-targets

# Run linter and formatting checks
cargo clippy --all-targets --all-features -- -D warnings
cargo fmt --all -- --check

# Build optimized release binary
cargo build --release

# Run CLI commands via release binary
cargo run --release -- doctor
cargo run --release -- devices --verbose
cargo run --release -- inspect tests/fixtures/sample.flac
cargo run --release -- decode tests/fixtures/sample.ogg

```

---

## Architecture

```text
sonar/
├── src/
│   ├── audio/          # S2: CPAL host discovery, device enumeration, and configuration inspection
│   ├── cli/            # CLI parsing, command dispatch, and structured output formatting
│   ├── decoder/        # S3: Symphonia audio demuxing, probing, track selection, and PCM decoding
│   │   ├── error.rs    # Classified DecoderError types
│   │   ├── format.rs   # Container probing, track selection, and metadata extraction
│   │   ├── metadata.rs # Native metadata types (AudioFileMetadata, TrackInfo, AudioTags)
│   │   ├── pcm.rs      # PcmChunk, PcmFormat, and numerical integrity checks
│   │   ├── source.rs   # MediaSource file opening and magic-byte container sniffing
│   │   └── stream.rs   # FileDecoder incremental packet decoding engine
│   ├── diagnostics/    # S2: Diagnostic inspection services and health reporting
│   ├── lib.rs          # Library root and public module exports
│   └── main.rs         # Application entrypoint
├── tests/
│   ├── decoder_tests.rs      # S3 multi-format decoding & error-handling integration suite
│   ├── diagnostics_tests.rs  # S2 audio diagnostics integration suite
│   └── fixtures/             # Deterministic synthetic test audio files and generator
└── docs/
    ├── architecture/   # System architecture and data flow documentation
    ├── decisions/      # Architecture Decision Records (ADR-0001 through ADR-0003)
    └── development/    # Sprint engineering and verification reports

```

All Symphonia types remain strictly internal to `src/decoder/`; public APIs expose only native SONAR types (`AudioFileMetadata`, `PcmChunk`, `PcmFormat`, `DecoderError`).

---

## Documentation

* **Architecture:** `docs/architecture/ARCHITECTURE.md`
* **Decisions:**
* `ADR-0001`: Initial Architecture & Foundations
* `ADR-0002`: Audio Device Discovery Subsystem
* `ADR-0003`: Audio Decoding & PCM Pipeline


* **Sprint Reports:**
* Sprint S1 Engineering Report
* Sprint S2 Engineering Report
* Sprint S3 Engineering Report
* Sprint S3.7-R Fixture Recovery Report



---

## License

This project is licensed under the MIT License. See `LICENSE` for details.

```