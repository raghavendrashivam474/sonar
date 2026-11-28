# ADR-0004: Realtime Playback & Lock-Free Audio Pipeline Architecture

- **Status:** Accepted
- **Date:** 2026-11-28
- **Sprint:** S4 (FIRST SOUND)

## Context
SONAR requires real-time local audio playback on Windows (WASAPI via CPAL) fed by the existing S3 Symphonia-based FileDecoder. The CPAL output callback executes on a high-priority real-time OS thread where blocking, heap allocation, file I/O, decoding, and FFT computation are strictly prohibited.

## Decision
1. **Dedicated Decoder Worker + Bounded SPSC Ring Buffer**:
   - Decoding runs on a dedicated producer thread owning Box<dyn AudioDecoder + Send>.
   - We implement a bounded, lock-free Single-Producer Single-Consumer (SPSC) ring buffer (src/pipeline/ring_buffer.rs) backed by a pre-allocated slice of AtomicU32 (storing 32::to_bits()) and cache-padded AtomicUsize head/tail cursors with Acquire/Release memory ordering.
   - **Why internal AtomicU32 SPSC over external crates**: It requires zero unsafe blocks, performs zero allocations after initialization, is wait-free on x86_64, and introduces zero third-party supply-chain risk.
2. **PCM Adaptation Before Buffering**:
   - PcmAdapter adapts channel counts and sample rates (when device native rate differs from track rate) on the decoder worker thread so the real-time callback only reads ready-to-play 32 samples, applies atomic volume scaling, clamps to [-1.0, 1.0], and writes to the CPAL output slice.
3. **Output Abstraction (OutputSink Trait)**:
   - Wraps CPAL stream creation in src/output/ while reusing S2 src/audio/ discovery. Enables deterministic hardware-free testing via a memory/mock sink.
4. **Non-Blocking Visualization Tap**:
   - A second small SPSC ring buffer transfers mono PCM frames to the visualization analyzer. If the visualization buffer is full, samples are dropped without blocking the decoder or audio callback.

## Consequences
- Guarantees real-time callback safety (zero locks, zero allocations, deterministic silence on underrun).
- Preserves S2 and S3 module boundaries untouched.
- Enables deterministic automated testing in CI where no physical audio device is attached.
