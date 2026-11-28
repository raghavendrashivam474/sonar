# ADR-0005: Terminal User Interface & Visualization Architecture

- **Status:** Accepted
- **Date:** 2026-11-28
- **Sprint:** S4 (FIRST SOUND)

## Context
SONAR S4 requires a minimal, responsive, recognizable terminal user interface displaying SONAR branding, track metadata, real-time playback state, elapsed progress, volume, output device, keyboard controls, and a live frequency spectrum visualizer.

## Decision
1. **Rendering & Input Stack**:
   - Adopt atatui for immediate-mode terminal layout/widgets and crossterm for Windows-compatible terminal events and raw-mode lifecycle management.
2. **Strict Terminal Restoration Guard**:
   - Wrap terminal initialization in an RAII TerminalSession guard plus a panic hook so raw mode and the alternate screen are always restored on normal exit, errors, or unexpected panics.
3. **Decoupled Data Contract (PlaybackDataSource Trait)**:
   - The TUI never touches CPAL streams or decoder internals. It communicates exclusively through a trait providing snapshot() -> PlaybackSnapshot and send_command(PlaybackCommand).
   - This allows rendering and keyboard tests to run against ratatui's TestBackend and a mock state provider with zero hardware or threading dependencies.
4. **FFT Spectrum Analyzer**:
   - Implement an in-crate Radix-2 Cooley-Tukey FFT with Hann windowing and logarithmic frequency band bucketing in src/visualization/, avoiding unnecessary external FFT dependencies while keeping full control over smoothing and zero-allocation buffer reuse.

## Consequences
- Clean separation between presentation (src/tui/) and playback engine (src/playback/).
- Full unit and integration testability of UI layouts and keyboard controls.
