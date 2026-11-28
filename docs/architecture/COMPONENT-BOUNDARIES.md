# SONAR — Component Boundaries Specification

**Effective Sprint:** S6.0.2  
**Status:** Approved Contract  

---

## 1. Boundary Matrix

```
[ Presentation (Flutter / TUI) ]
│ ▲
AppCommand │ │ AppEvent / Snapshots (10-60 Hz)
▼ │
[ Application Service / Orchestrator ]
│ │
▼ ▼
[ Domain Layer ] [ Infrastructure / Providers ]
│ │
│ (PCM Demux/Decode) │ (Resolved Stream Source)
▼ ▼
[ Audio Engine: Lock-Free SPSC Buffer -> CPAL Sink ]
│
▼
[ Platform OS Audio / Media Session ]
```

---

## 2. Detailed Subsystem Boundaries

### 2.1 Domain Layer
- **Responsibility:** Invariant domain entities and value objects.
- **Key Concepts:** `TrackId`, `TrackMetadata`, `PlaybackQueue`, `PlaylistItem`, `PlaybackState`, `AudioFormatSpec`.
- **Isolation Rule:** Compiles with zero awareness of CPAL, Symphonia, SQLite, Flutter Rust Bridge, or Tokio.

### 2.2 Audio Engine Subsystem
- **Responsibility:** High-performance, low-latency audio rendering.
- **Key Modules (Existing):** `src/audio/`, `src/decoder/`, `src/pipeline/`, `src/output/`, `src/visualization/`.
- **Boundary Boundary Rules:**
  - Operates via lock-free SPSC producer/consumer handles (`PcmProducer`, `PcmConsumer`).
  - Audio rendering thread communicates with control thread strictly via atomic variables (`SharedAudioControls`) and ring buffer pointers (`RingBufferMetrics`).
  - Decoding runs on a dedicated background OS thread (`DecoderWorker`), decoupled from audio hardware timing.

### 2.3 Application Layer
- **Responsibility:** Service orchestration, state machine coordination, command routing, and event broadcasting.
- **Key Concepts:** `PlaybackDataSource`, `ApplicationFacade`, `CommandDispatcher`, `EventBroadcaster`.
- **Boundary Rules:**
  - Presentation layers never invoke Audio Engine internals directly; all actions flow through `execute(AppCommand)`.
  - Exposes thread-safe, non-blocking snapshots (`PlaybackSnapshot`) for UI rendering.

### 2.4 Infrastructure Layer
- **Responsibility:** Concrete data storage, metadata caching, network stream fetching, and external provider integration.
- **Key Concepts:** `TrackRepository`, `PlaylistStorage`, `MusicProvider`, `HttpStreamResolver`.
- **Boundary Rules:**
  - All I/O operations are asynchronous or execute on dedicated worker threads.
  - Failures in infrastructure (e.g. network timeout) emit structured domain errors and never panic the audio pipeline.

### 2.5 Platform Layer
- **Responsibility:** Operating-system integration.
- **Key Concepts:** Android `MediaSessionCompat`, `AudioFocusChangeListener`, Windows SMTC (System Media Transport Controls), Linux MPRIS.
- **Boundary Rules:**
  - Adapts OS events (e.g. headphone unplugged, call incoming) into standard `AppCommand` invocations (e.g. `AppCommand::Pause`).

### 2.6 Presentation Layer
- **Responsibility:** User interaction, key/touch input, reactive layout rendering.
- **Key Concepts:** `TerminalUI` (Ratatui), `FlutterApp` (Dart), desktop window state.
- **Boundary Rules:**
  - Consumes point-in-time snapshots (`PlaybackSnapshotDto`) at bounded polling rates (10–60 Hz).
  - Emits user commands asynchronously.
