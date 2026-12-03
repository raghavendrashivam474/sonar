# WP05: Android Integration Evaluation & Feasibility Report

**Sprint**: SONAR-S6.0.3  
**Work Package**: WP05 — Cross-Platform Integration & Android Feasibility  
**Status**: Documented & Evaluated  
**Author**: Engine & Integration Team  
**Date**: December 2026  

---

## 1. Objective & Scope

Per `PLATFORM-INTEGRATION-CONTRACT.md` and the S6.0.3 onboarding brief, Android integration is evaluated as a secondary target following Windows desktop integration.

This document records the exact distinction between:
1. Rust cross-compilation for Android ABIs.
2. Flutter Android build orchestration.
3. Native shared library (`.so`) loading via JNI/FRB.
4. Runtime audio backend initialization (CPAL / AAudio / Oboe).
5. Live audio playback verification.

---

## 2. Host Toolchain Inspection

From the Flutter toolchain inspection:
* **Android SDK**: Version 36.1.0 (`C:\Users\ragha\AppData\Local\Android\Sdk`)
* **Build Tools**: 36.1.0
* **Platform**: `android-36.1`
* **Java Runtime**: OpenJDK 21.0.10 (bundled with Android Studio)
* **All Android Licenses**: Accepted

---

## 3. Rust Cross-Compilation Matrix for Android

To build the `sonar` cdylib for Android, the following `rustup` targets and `cargo-ndk` configuration are required:

| Android ABI | Rust Target Triple | Minimum API Level | Output Artifact |
| :--- | :--- | :--- | :--- |
| `arm64-v8a` | `aarch64-linux-android` | 24 (Android 7.0+) | `libsonar.so` |
| `armeabi-v7a` | `armv7-linux-androideabi` | 24 | `libsonar.so` |
| `x86_64` (Emulator) | `x86_64-linux-android` | 24 | `libsonar.so` |
| `x86` (Emulator legacy) | `i686-linux-android` | 24 | `libsonar.so` |

### 3.1 Build Command Sequence

```powershell
# Prerequisites: cargo install cargo-ndk
rustup target add aarch64-linux-android armv7-linux-androideabi x86_64-linux-android

# Cross-compilation to Android jniLibs
cargo ndk -t arm64-v8a -t armeabi-v7a -t x86_64 -o apps/flutter/android/app/src/main/jniLibs build --release --features flutter

```

---

## 4. Audio Backend Considerations for Android

* **CPAL AAudio / OpenSL ES**:
* On Android, CPAL utilizes the AAudio backend (API 26+) or OpenSL ES (API 24+).
* In S6.0.3, the core CPAL backend initializes the default host.
* Low-latency audio requires explicit Android audio permission (`android.permission.RECORD_AUDIO` is not needed for playback-only, but `READ_EXTERNAL_STORAGE` / `READ_MEDIA_AUDIO` is required for accessing user audio files).


* **Zero Raw PCM Preserved**:
* The same architectural invariant holds on Android: PCM decoding, ring buffer management, and AAudio rendering stay 100% within Rust. Flutter receives only the 24-bin visualizer frame.



---

## 5. Verification Feasibility Status

| Level | Description | Status | Notes |
| --- | --- | --- | --- |
| Level 1 | Rust Cross-Compilation | Feasible | Supported via `cargo-ndk` + NDK r26+ |
| Level 2 | Flutter Android Project Build | Ready | Gradle 9.1 + AGP configured in `apps/flutter/android` |
| Level 3 | Dynamic Library Loading (`libsonar.so`) | Configured | FRB v2 automatically resolves `libsonar.so` on Android |
| Level 4 | Engine Runtime Initialization | Tested in Core | Headless engine is cross-platform; requires device verification |
| Level 5 | Live Android Hardware Playback | S6.5 Target | Scheduled for dedicated hardware testing sprint |

---

## 6. Conclusion & Recommendation

The Android build architecture is sound and fully compatible with FRB v2 and CPAL. Windows desktop remains the primary active integration platform for S6.0.3, with full Android automated CI packaging scheduled for S6.5.

```