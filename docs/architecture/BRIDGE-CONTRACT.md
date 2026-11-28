# SONAR — Flutter Rust Bridge (FRB v2) Integration Contract

**Document Version:** 1.0.0  
**Effective Sprint:** S6.0.2  
**Status:** Approved Specification  

---

## 1. Bridge Role & Technology Isolation

Flutter Rust Bridge (FRB v2) serves strictly as an **Application Integration Boundary**. It facilitates asynchronous command dispatch and event serialization between Flutter (Dart) and the SONAR Core (Rust).

FRB does not own the SONAR architecture. The core Rust library compiles completely independently without FRB when building for CLI, TUI, or headless targets.

---

## 2. Cardinal Prohibition: Zero Raw PCM over Bridge

**CRITICAL RULE:** Raw PCM audio buffers must **NEVER** cross the Flutter Rust Bridge or JNI boundary.
- **Reasoning:** Transferring 44.1 kHz / 48.0 kHz 32-bit floating-point audio frames over FFI incurs extreme marshaling overhead, memory copying, GC pressure on Dart, and destroys real-time audio thread determinism.
- **Enforcement:** Audio decoding, lock-free ring buffering, volume scaling, and hardware rendering occur 100% natively in Rust via CPAL / native sinks. The bridge carries only lightweight DTOs, commands, and downsampled visualizer frames.

---

## 3. Communication Rates & Payload Budgets

| Data Stream | Transfer Rate | Payload Size | Delivery Mechanism |
|---|---|---|---|
| **User Commands** | On Demand / Event-Driven | < 1 KB | Async Rust FFI Call |
| **Playback Snapshot** | 10 Hz (100ms interval) | ~256 bytes | Stream / Polled DTO |
| **Spectrum Visualizer** | 30–60 Hz | ~256 bytes (64 `f32` bars) | Zero-copy `SyncSender` / FRB Stream |
| **Queue Snapshot** | On Change | ~1–10 KB | Serialized DTO Stream |
