# S6.0.1 Platform Compatibility & Android Feasibility Matrix

**Document ID**: S6_0_1_PLATFORM_COMPATIBILITY  
**Sprint**: S6.0.1 (Architecture & System Discovery Baseline)  
**Author**: Engineering Team  
**Status**: APPROVED  
**Target Codebase**: `v-0.0.5` (`1e284cc6e2c94515597f477f11c7054f00017249`)  
**Date**: March 2025  

---

## 1. Executive Summary

A critical objective of Sprint S6 is establishing the technical foundation for transforming SONAR from a Windows-only terminal utility into a high-fidelity, cross-platform audio player supporting desktop (Windows, macOS, Linux) and mobile (Android, iOS) platforms via a shared Rust core and a Flutter presentation layer.

This evaluation examines:
1. The portability of all current crates and internal modules.
2. The platform audio output backends provided by `cpal 0.18.2`.
3. The cross-compilation toolchain requirements for Android (specifically `aarch64-linux-android`).
4. System audio lifecycle constraints including background playback, audio focus, and media session controls.
5. The required feature gating architecture to decouple desktop terminal dependencies (`ratatui`, `crossterm`) from shared library builds.

**Verification Milestone**: During S6.0.1 audit execution, `cargo check --target aarch64-linux-android` succeeded cleanly on the unmodified `v-0.0.5` codebase without a single compilation error or warning.

---

## 2. Platform Compatibility Matrix

| Platform | Target Triple | Tier | Audio Backend (CPAL) | Rust Core Portability | Terminal UI Support | Target Audio Latency |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| **Windows** | `x86_64-pc-windows-msvc` | Tier 1 (Host) | WASAPI (Default) / DirectSound | 100% Native | Full (Crossterm/Ratatui) | 10–25 ms |
| **Android** | `aarch64-linux-android` | Tier 1 (Mobile) | AAudio (API 26+) / OpenSL ES | 100% Verified in S6.0.1 | Disabled (Feature Gated) | 15–40 ms |
| **Android** | `armv7-linux-androideabi` | Tier 2 (Mobile) | AAudio / OpenSL ES | Fully Compatible | Disabled (Feature Gated) | 20–50 ms |
| **Android** | `x86_64-linux-android` | Tier 2 (Emulator) | AAudio / OpenSL ES | Fully Compatible | Disabled (Feature Gated) | 20–50 ms |
| **macOS** | `aarch64-apple-darwin` | Tier 2 (Desktop) | CoreAudio | Fully Compatible | Full (Crossterm/Ratatui) | 5–15 ms |
| **macOS** | `x86_64-apple-darwin` | Tier 2 (Desktop) | CoreAudio | Fully Compatible | Full (Crossterm/Ratatui) | 5–15 ms |
| **Linux** | `x86_64-unknown-linux-gnu` | Tier 2 (Desktop) | ALSA / PulseAudio / PipeWire | Fully Compatible | Full (Crossterm/Ratatui) | 10–30 ms |
| **iOS** | `aarch64-apple-ios` | Tier 3 (Mobile) | CoreAudio | Fully Compatible | Disabled (Feature Gated) | 10–20 ms |

---

## 3. Codebase Portability Audit

A comprehensive static analysis across all 39 Rust source files in `src/` confirmed:
1. **Zero OS-specific `#[cfg(...)]` gates**: The codebase relies entirely on cross-platform Rust standard library abstractions.
2. **Zero raw Win32 / platform-specific FFI calls**: All OS audio interactions are fully abstracted through `cpal`.
3. **Zero `unsafe` blocks**: Memory safety is completely guaranteed across all target architectures.
4. **Pure Rust Decoders**: `symphonia` decoders (WAV, MP3, FLAC, Vorbis) are implemented in 100% safe, pure Rust with no C/C++ library dependencies (e.g., `libflac`, `ffmpeg`).
5. **Pure Rust DSP**: The Radix-2 FFT and Hann windowing implementations in `src/visualization/` are pure Rust algorithms without architecture-specific SIMD intrinsics.

---

## 4. Audio Backend Architecture & Mobile Constraints

### 4.1 Windows (WASAPI)
- Uses CPAL's WASAPI backend in shared mode by default.
- Handles standard audio device change events and system sample rate negotiation (typically 44.1 kHz or 48.0 kHz F32).
- Thread scheduling uses standard Windows multimedia class scheduler service (MMCSS).

### 4.2 Android Audio Architecture
- **CPAL Android Implementation**: `cpal 0.18.2` interfaces with Android audio via the native `AAudio` API (on Android 8.0 / API Level 26 and higher) or falls back to `OpenSL ES` (for legacy Android).
- **NDK Dependencies**: `cpal` links against `libaaudio.so`, `libOpenSLES.so`, and standard Android NDK logging libraries.
- **Audio Thread Priority**: AAudio provides low-latency execution callbacks on high-priority audio threads. However, Android requires explicit permission and foreground service declaration (`android.permission.FOREGROUND_SERVICE_MEDIA_PLAYBACK`) to prevent the OS process manager from killing or suspending the audio worker threads when the app enters the background.

### 4.3 macOS and iOS (CoreAudio)
- CPAL uses native `AudioUnit` callbacks.
- On iOS, audio session lifecycle (`AVAudioSessionCategoryPlayback`) must be activated via Swift/Objective-C platform channels to permit background playback.

### 4.4 Linux (ALSA / PulseAudio / PipeWire)
- CPAL dynamically binds to ALSA (`libasound.so.2`) or PulseAudio (`libpulse.so.0`).
- Cross-compilation for generic Linux requires `libasound2-dev` headers.

---

## 5. Android Toolchain & Build Pipeline

To build SONAR for Android, the following toolchain components are required:

```text
[Flutter Frontend (Dart)]
│
▼ (Platform Channel / JNI Invocation)
[libsonar.so (Rust cdylib)]
│ ├── Compiled with cargo-ndk
│ └── Links against Android NDK r25b+ (API Level 26+)
▼
[AAudio / OpenSL ES]
▼
[Android Audio HAL / Hardware]
```

### 5.1 Prerequisites and Configuration

1. **Rust Target Triples**:
   ```bash
   rustup target add aarch64-linux-android
   rustup target add armv7-linux-androideabi
   rustup target add x86_64-linux-android

```

* **Android NDK:** NDK version r25b (`25.2.9519653`) or higher.
* **Cargo Helper Tool:** `cargo-ndk` (v3.5+), which sets appropriate `CC`, `AR`, `CFLAGS`, and `LDFLAGS` environment variables for target NDK sysroots.
* **Minimum SDK:** API Level 26 (Android 8.0 Oreo) to guarantee native AAudio backend support.
* **Target SDK:** API Level 34 (Android 14).

### 5.2 Build Command Example

```bash
cargo ndk -t arm64-v8a -o ./android/app/src/main/jniLibs build --release --features mobile

```

---

## 6. Dependency and Feature Gating Strategy

Currently, `ratatui` 0.29 and `crossterm` 0.28 are unconditionally compiled into `sonar_lib`. When compiling for Android or iOS, terminal dependencies add unnecessary binary size and fail to link if terminal sysroot primitives are missing.

**Recommended `Cargo.toml` Restructuring for S6.0.2:**

```toml
[package]
name = "sonar"
version = "0.1.0"
edition = "2021"

[lib]
name = "sonar_lib"
crate-type = ["lib", "cdylib", "staticlib"]

[features]
default = ["cli", "tui"]
cli = ["dep:crossterm"]
tui = ["dep:ratatui", "cli"]
flutter = [] # Enables FRB entrypoints and event channels

[dependencies]
# Core Audio & Decoding (Always Included)
cpal = "0.18.2"
symphonia = { version = "0.5.4", features = ["wav", "pcm", "mp3", "flac", "ogg", "vorbis"] }

# Terminal UI (Optional / Desktop Only)
ratatui = { version = "0.29", optional = true }
crossterm = { version = "0.28", optional = true }

# Flutter Rust Bridge (Optional / Mobile & Flutter Desktop)
flutter_rust_bridge = { version = "2.0", optional = true }

```

---

## 7. Mobile Platform Audio Lifecycle Integration

Mobile operating systems enforce strict audio session and power management policies that do not exist on desktop operating systems.

```text
┌────────────────────────────────────────────────────────┐
│                   Android OS Lifecycle                 │
│                                                        │
│  [Incoming Phone Call] ──► Audio Focus Transient Loss  │
│                                  │                     │
│                                  ▼                     │
│                       [Sonar Flutter Host]             │
│                                  │ (FRB: pause)        │
│                                  ▼                     │
│                       [Sonar Rust Core]                │
│                                  │                     │
│                                  ▼                     │
│                 [PlaybackController: Pause]            │
└────────────────────────────────────────────────────────┘

```

* **Audio Focus Handling:**
* On Android, `AudioManager.OnAudioFocusChangeListener` handles interruptions (e.g., telephone calls, navigation alerts).
* The Flutter/Kotlin host receives OS focus changes and dispatches `PlaybackCommand::Pause` or `PlaybackCommand::SetVolume` to the Rust engine via FRB.


* **Lock Screen & Media Controls:**
* **Android:** `MediaSessionCompat` / `MediaSessionService` with `MediaNotificationManager`.
* **iOS:** `MPNowPlayingInfoCenter` and `MPRemoteCommandCenter`.
* The Flutter host updates track metadata (title, artist, duration, playback state) to the OS media service based on snapshots received from Rust.


* **Background Audio Keepalive:**
* **Desktop:** Engine threads continue executing indefinitely while the process is active.
* **Mobile:** Engine playback thread will be suspended within seconds of screen lock unless an active foreground service notification with an active audio stream is registered.



---

## 8. Conclusion & S6.0.2 Roadmap Action Items

* **Zero Portability Blockers:** The core audio engine, decoders, resampler, and lock-free buffers are 100% portable and compile for Android without modification.
* **Crate Gating Required:** Decouple `ratatui` and `crossterm` behind feature flags in S6.0.2 to support clean `cdylib` builds for mobile.
* **Establish Android CI Target:** Integrate `cargo check --target aarch64-linux-android` into CI quality gates during S6.0.2.

```