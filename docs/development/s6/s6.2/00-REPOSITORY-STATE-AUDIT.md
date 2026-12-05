# SONAR S6.2 — Stage 1: Repository State & Architecture Audit

## 1. Baseline Verification
- **Branch:** `main`
- **Release Baseline:** `v-0.0.6.1`
- **Commit:** `4205d8a`
- **Working Tree:** Clean
- **Baseline Test Suite:** 101 unit tests + 19 integration tests passing (120 total).

## 2. Existing Subsystem Ownership

| Subsystem | Location | Current Authority | Responsibilities |
|---|---|---|---|
| Audio Sink / Stream | `src/output/` | `CpalAudioSink` | CPAL output device, ring buffer consumer callback. |
| Decoder Pipeline | `src/decoder/`, `src/pipeline/` | `DecoderWorker`, `SpscRingBuffer` | Symphonia decoding, ring buffer producer. |
| Audio Execution | `src/playback/` | `PlaybackController` | Single execution authority for stream lifecycle and buffer draining. |
| Domain Models | `src/domain/` | `Track`, `Queue`, `PlaybackContext` | Invariant-enforced data types and pure state machines. |
| Bridge Actor | `src/bridge/` | `sonar-bridge-coordinator` | Actor thread owning `PlaybackController` and `SpectrumAnalyzer`. |
| Presentation | `apps/flutter/` | `AudioController` | Flutter UI, telemetry polling at 10Hz, FFT polling at 30Hz. |

## 3. Playback Lifecycle & Completion Analysis
- `PlaybackController::update_lifecycle()` checks `RingBufferMonitor::metrics().is_drained()`.
- When drained, `PlaybackController` sets `state = PlaybackState::Completed` and pauses the sink.
- In `src/bridge/service.rs`, `run_actor_loop` calls `update_lifecycle()` every 20ms.
- S6.2 application coordinator will use this 20ms tick to detect `Completed`, advance the `Queue`, and start the next track automatically without Flutter intervention.
