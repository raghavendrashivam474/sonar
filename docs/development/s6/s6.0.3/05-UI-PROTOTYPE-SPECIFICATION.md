# WP04: UI Prototype & Flutter Application Shell Specification

* **Sprint:** SONAR-S6.0.3
* **Work Package:** WP04 — Flutter Application Shell & Playback Prototype
* **Status:** Completed
* **Author:** Engine & Integration Team
* **Date:** March 2025

---

## 1. Architectural Scope & Intent

WP04 establishes the visual and interactive front-end for the SONAR audio player in `apps/flutter/lib/`. The user interface is cleanly decoupled from the Rust engine internals through the FRB v2 DTO layer, conforming to `APPLICATION-CONTRACT.md`.

---

## 2. Component Hierarchy & Layout

The UI shell is implemented as a single-screen responsive Material 3 desktop/mobile application:

```text
SonarApp (MaterialApp)
└── SonarPlayerScreen (Scaffold)
    ├── AppBar
    │   ├── Logo / Graphic EQ Icon
    │   ├── App Title ('SONAR')
    │   ├── Engine Status Badge ('ENGINE READY' / 'STARTING...')
    │   └── Re-initialize Action Button
    └── Body (ConstrainedBox, max-width 800px)
        └── SingleChildScrollView (Padding 16px)
            ├── [Error Card] (Conditional on state.errorMessage)
            ├── [Engine Banner & Version Label]
            ├── TrackInfoWidget (Metadata & Playback Position)
            ├── VisualizerWidget (24-Band Spectrum Canvas)
            ├── PlaybackControlsWidget (Play/Pause, Stop, Volume, Mute)
            └── FileSelectorWidget (Path input & Quick-load Fixture chips)

```

---

## 3. UI Component Details

### 3.1 `TrackInfoWidget`

* **Track Artwork Slot:** Styled placeholder container with `Icons.music_note`.
* **Metadata Header:** Title (`track.title`), Artist, and Album tags with overflow ellipsis handling.
* **State Badge:** Real-time state indicator chip (`Playing`, `Paused`, `Ready`, `Stopped`).
* **Progress Indicator:** `LinearProgressIndicator` calculated as `elapsed_ms / total_duration_ms`.
* **Duration Counter:** Formatted `mm:ss` timestamp for elapsed and total durations.
* **Hardware Info:** Displays active audio output device name (`snapshot.deviceName`).

### 3.2 `VisualizerWidget` (`CustomPainter`)

* **Spectrum Canvas:** Renders 24 logarithmic frequency bands computed by Rust FFT.
* **Visual Styling:** Vertical gradient bars (primary to tertiary color seed) with rounded corners and subtle background slots.
* **Framerate Target:** 30 Hz refresh rate driven by `AudioController` timer.
* **FFI Safety:** Receives only precomputed 24 float magnitudes (`VisualizerFrameDto`), preserving Zero Raw PCM over FFI.

### 3.3 `PlaybackControlsWidget`

* **Play / Pause Toggle Button:** Large filled icon button reflecting instantaneous engine state.
* **Stop Button:** Outlined button issuing `bridge_stop()`.
* **Volume Slider:** Linear slider (`0.0..=1.0`) with percentage readout and 100 discrete divisions.
* **Mute Toggle:** Dynamic icon button (`volume_up`, `volume_down`, `volume_off`) toggling mute without resetting slider position.

### 3.4 `FileSelectorWidget`

* **Text Input:** Direct path text field for arbitrary `.wav`, `.flac`, `.mp3`, or `.ogg` audio files.
* **Load Button:** Action button with loading spinner indicator while decoding headers.
* **Built-in Fixture Chips:** Fast one-click loading of test fixtures:
* **Sine Wave 440 Hz (WAV):** `assets/audio/tone_440hz_sine.wav`
* **Stereo FLAC Fixture:** `assets/audio/fixture_stereo.flac`
* **48 kHz WAV Fixture:** `assets/audio/fixture_48k.wav`



---

## 4. State Management & Polling Architecture (`AudioController`)

`AudioController` inherits from `ValueNotifier<AudioPlayerState>`:

* **Decoupled Asynchronous Invocations:** Playback commands (`play`, `pause`, `stop`, `setVolume`, `toggleMute`, `loadFile`) are dispatched via async bridge methods.
* **Telemetry Stream (10 Hz):** Periodic timer queries `bridge_get_snapshot()` every 100ms, updating position and buffer health without UI stutter.
* **Visualizer Stream (30 Hz):** Dedicated timer queries `bridge_get_visualizer_frame()` every 33ms for smooth spectrum animation.
* **Resource Cleanup:** `dispose()` cancels both timers and invokes `bridge_shutdown()` to release underlying audio hardware cleanly.

---

## 5. Verification & Acceptance Criteria Traceability

* **AC-17 (Flutter Project Compilation):** Clean analysis (`flutter analyze` - 0 issues).
* **AC-18 (Playback Controls Widget):** Play/Pause, Stop, Volume Slider, Mute toggle implemented.
* **AC-19 (Track Metadata Display):** Title, Artist, Album, Elapsed/Total time rendered.
* **AC-20 (Progress Bar / Position Slider):** Dynamic linear progress bar reflecting stream progress.
* **AC-21 (Real-Time Visualizer Widget):** 24-band spectrum visualizer rendered via `CustomPainter`.
* **AC-22 (File Selection / Loading Interface):** File path input and fixture loading chips.
* **AC-23 (Error Display):** Dismissible error card displaying actionable error messages.
* **AC-29 (Flutter UI Component Tests):** 8 passing unit/widget tests in `widget_test.dart` and `bridge_contract_test.dart`.

```