# SONAR

**SONAR** is a high-performance, cross-platform audio engine and music playback ecosystem written in Rust.

**Current Operational Baseline:** `SONAR-S6.0.2` (Architecture Contract Finalization & Core Engine Hardening)

---

## Current Implemented Capabilities

- **Real-Time Audio Engine:** Low-latency playback via CPAL/WASAPI with zero heap allocations on the audio callback path, atomic volume/mute controls, and lock-free SPSC ring buffering.
- **Multi-Format Audio Decoding:** Container probing and incremental PCM decoding for **WAV**, **FLAC**, **MP3**, and **OGG/Vorbis** via Symphonia (`=0.5.4`).
- **Interactive Terminal UI:** Restrained dark cyan/emerald terminal interface built with `ratatui` and `crossterm`, featuring track metadata, real-time progress gauge, volume/mute badges, active output device readout, and a panic-safe terminal guard.
- **Live Frequency Spectrum:** Non-blocking audio tap feeding a 1024-point Hann-windowed Radix-2 Cooley-Tukey FFT spectrum analyzer rendering logarithmic frequency bars at ~30 FPS.
- **Audio Diagnostics (`sonar doctor`):** Host enumeration, device capability inspection, supported stream ranges, and automated subsystem health checks.
- **Structured Diagnostics:** Non-blocking structured logging via the standard `log` facade.

---

## Cargo Features

| Feature | Description | Default |
| :--- | :--- | :--- |
| `cli` | Command-line interface parser and text output commands (`devices`, `doctor`, `inspect`, `decode`) | Yes |
| `tui` | Interactive terminal UI for `sonar play` (includes `ratatui` & `crossterm`) | Yes |
| `flutter` | Reserved marker for Flutter Rust Bridge integration surface | No |

---

## CLI Usage

```bash
# Play an audio file in the interactive terminal UI
cargo run --release -- play <FILE>

# Inspect audio container, track codec, and metadata tags
cargo run -- inspect <FILE>

# Incremental test-decode of an audio file through EOF with audio statistics
cargo run -- decode <FILE>

# List available audio output devices
cargo run -- devices
cargo run -- devices --verbose

# Run comprehensive audio subsystem diagnostics
cargo run -- doctor
```

---

## Planned Capabilities (Forward Roadmap)

- **S6.1:** Rich Domain Models (`Track`, `Artist`, `Album`, `Playlist`) and Multi-Track Queue Management.
- **S6.2:** Shared Application Core with unified Command/Query/Event dispatch.
- **S6.3:** Local Library Indexing & SQLite Persistence with FTS5 search.
- **S6.4:** Legal Online Music Provider Integrations (Jamendo, Internet Archive).
- **S6.5:** Modern Desktop GUI (Flutter Desktop via Flutter Rust Bridge v2).
- **S6.6:** Android Integration with Native `AudioFocus`, Foreground Playback Service, and `MediaSession`.