# SONAR — Architecture Contract & Subsystem Charter

**Document Version:** 1.0.0  
**Effective Sprint:** S6.0.2  
**Status:** Approved Architecture Contract  
**Scope:** Universal governing contracts across all target platforms (Desktop, Mobile, Embedded/CLI)

---

## 1. Architectural Mission & Philosophy

SONAR is a multi-surface, cross-platform audio ecosystem delivering high-fidelity local and provider-streamed music playback, multi-track queue management, library indexing, and real-time visualization.

### Core Architectural Axiom: Technology Agnosticism
Technology selections are **implementation decisions**, never architectural identities:
- **Rust:** Audio processing, lock-free ring buffering, FFT visualization, real-time safety, core domain invariants.
- **Flutter / Dart:** Cross-platform multi-surface presentation layer (Desktop GUI, Mobile GUI).
- **Kotlin:** Android-specific platform services (MediaSession, AudioFocus, Foreground Lifecycle, Bluetooth/Headset routing).
- **SQLite:** Local metadata persistence and indexed full-text track retrieval.
- **FFI / IPC / Network:** Bounded communication mechanisms chosen strictly by latency, throughput, and safety boundaries.

Every technology must justify its adoption through empirical metrics: real-time predictability, memory safety, cross-platform portability, maintainability, and operational cost.

---

## 2. Universal Subsystem Classification

SONAR strictly enforces six discrete architectural subsystems with unidirectional flow:

```
┌────────────────────────────────────────────────────────┐
│ Presentation Layer │
│ (Terminal UI, Flutter Desktop, Flutter Mobile, Web) │
└──────────────────────────┬─────────────────────────────┘
│ (Commands / Queries / Events)
▼
┌────────────────────────────────────────────────────────┐
│ Application Layer │
│ (ApplicationService, QueueOrchestrator, Facade) │
└────────────┬─────────────────────────────┬─────────────┘
│ │
▼ ▼
┌─────────────────────────┐ ┌──────────────────────────┐
│ Domain Layer │ │ Infrastructure Layer │
│ (Track, Playlist, State)│ │(SQLite, Providers, Net) │
└────────────▲────────────┘ └──────────────────────────┘
│
▼
┌────────────────────────────────────────────────────────┐
│ Audio Engine │
│ (Decoding, SPSC RingBuffer, Gain, CPAL / Platform Sink)│
└──────────────────────────┬─────────────────────────────┘
│
▼
┌────────────────────────────────────────────────────────┐
│ Platform Layer │
│ (Android MediaSession, WASAPI, Linux ALSA, AudioFocus)│
└────────────────────────────────────────────────────────┘
```

### Subsystem Summary

| Subsystem | Core Ownership | Prohibited Operations |
|---|---|---|
| **Domain** | Pure data models (`Track`, `Playlist`, `Queue`, `PlaybackState`, identifiers). Independent of I/O, UI, and external crates. | No networking, no file handles, no UI bindings, no database drivers. |
| **Audio Engine** | Symphonia decoding, sample conversion, lock-free SPSC buffer, volume/gain scaling, output rendering. | No heap allocations in RT callback, no blocking I/O, no UI rendering, no cross-language buffer passing. |
| **Application** | Facade coordinating playback workflows, queue logic, provider resolution, command execution, and event emission. | No direct audio hardware access, no direct UI widget tree manipulation. |
| **Infrastructure** | Concrete persistence (SQLite), external provider streaming (Jamendo, Archive.org), filesystem access. | Never executed synchronously on the real-time audio thread or UI render thread. |
| **Platform** | OS lifecycle, AudioFocus negotiation, MediaSession notifications, hardware key routing. | Domain logic must not leak into OS-specific platform adapters. |
| **Presentation** | UI widgets, keyboard/pointer event handling, reactive rendering of `PlaybackSnapshot`. | Must never directly manipulate audio callback or decode audio buffers. |

---

## 3. Real-Time Audio Guarantees (Non-Negotiable)

1. **Zero Dynamic Allocation in Callback:** The real-time audio callback (`CpalAudioSink` or equivalent platform sink) must never invoke the system memory allocator (`malloc`, `realloc`, `free`, `Vec::resize`).
2. **Zero Blocking & Synchronization Locks:** Audio callbacks must never acquire blocking primitives (`Mutex`, `RwLock`, `mpsc::channel`). Lock-free atomics and SPSC ring buffers must mediate thread boundaries.
3. **Bounded Audio Buffering:** The audio pipeline uses a fixed-capacity SPSC ring buffer (~250ms latency headroom). Consumer underruns fill silence and increment atomic counters without crashing.
4. **No Raw PCM Bridge Transport:** Raw PCM buffers must never cross FFI or inter-process communication boundaries to presentation layers.
