# SONAR — S4 Implementation Plan

| Stage | Scope | Verification |
|---|---|---|
| **S4.0** | Repository audit, architecture, implementation plan, ADR-0004 & ADR-0005 | Baseline 62/62 tests green |
| **S4.1** | src/pipeline/: PcmAdapter (channel mix, linear resampler, clamping) + lock-free bounded SPSC RingBuffer | Unit tests for mono/stereo, resampling, underrun, overflow/backpressure |
| **S4.2** | src/output/: CPAL stream selection reusing src/audio/, real-time callback, OutputSink trait & mock sink | Unit tests for config matching and callback formatting |
| **S4.3** | src/playback/: State, commands, events, decoder worker, lifecycle & PlaybackController | Hardware-independent lifecycle tests (Play/Pause/Stop/EOF/Errors) |
| **S4.4** | src/tui/: Ratatui + Crossterm foundation, branding, NOW PLAYING, progress, device status, terminal guard | Headless TestBackend rendering tests |
| **S4.5** | Interactive keyboard controls (Space, S, +/-, Q) wired to real PlaybackCommands | Input-to-command dispatch tests |
| **S4.6** | src/visualization/: Bounded analysis tap, FFT analyzer, smoothed spectrum bars in TUI | Sine-wave peak bin & silence tests |
| **S4.7** | Audible deterministic MP3 fixture, CLI sonar play <FILE> entry, full integration & regression reports | All S1–S4 tests, clippy, fmt, release build |
