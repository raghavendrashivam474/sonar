# SONAR — Communication Contracts & Concurrency Semantics

**Effective Sprint:** S6.0.2  
**Status:** Approved Contract  

---

## 1. Interaction Taxonomy: Commands, Queries, Events

Communication across subsystem boundaries is strictly categorized into three patterns:

### 1.1 Commands (Mutating Operations)
- **Intent:** Request a state change or action execution.
- **Semantics:** Dispatched asynchronously or synchronously via the Application Layer facade.
- **Examples:** `LoadTrack`, `Play`, `Pause`, `Stop`, `SetVolume`, `Seek` (Proposed), `EnqueueTrack` (Proposed).
- **Return Type:** `Result<CommandAck, ApplicationError>` — Immediately validates preconditions without blocking on long-running stream completions.

### 1.2 Queries (Non-Mutating Inspection)
- **Intent:** Inspect current state or retrieve data snapshots without side effects.
- **Semantics:** Must execute in bounded time (`O(1)` for real-time playback snapshots; indexed query for persistence).
- **Examples:** `GetPlaybackSnapshot`, `GetSpectrumFrame`, `GetQueueSnapshot` (Proposed), `SearchLibrary` (Proposed).

### 1.3 Events (State Notifications)
- **Intent:** Broadcast state transitions or asynchronous error occurrences to presentation or platform listeners.
- **Semantics:** Non-blocking publish-subscribe or bounded polling.
- **Examples:** `PlaybackStateChanged`, `TrackCompleted`, `AudioDeviceDisconnected`, `DecoderErrorOccurred`.

---

## 2. Threading & Concurrency Model

| Thread / Execution Context | Owner Subsystem | Communication Mechanism | Blocking Permitted? |
|---|---|---|---|
| **Audio Render Callback** | Audio Engine (`CpalAudioSink`) | Lock-free SPSC `PcmConsumer`, Atomic `SharedAudioControls` | **NEVER** (Strict RT) |
| **Decoder Worker Thread** | Audio Engine (`DecoderWorker`) | Lock-free SPSC `PcmProducer`, `mpsc::Receiver<WorkerSignal>` | Bounded file/stream read only |
| **Spectrum Analyzer Thread** | Visualization (`SpectrumAnalyzer`) | Bounded `SyncSender<Vec<f32>>`, shared atomic/mutex state | Bounded wait on channel |
| **Application Control Thread** | Application (`PlaybackController`) | Method dispatch / FFI calls | Non-blocking coordination |
| **Presentation / UI Thread** | Presentation (Ratatui / Flutter) | Snapshot polling (10-60 Hz) & command submission | UI frame budget (<16ms) |

---

## 3. Ownership, Lifetimes, and Shutdown Semantics

1. **Stream Preemption:** Loading a new track while one is playing must cleanly cancel the active `DecoderWorker` (`AtomicBool` cancel flag + channel signal), join the worker thread outside the audio callback, and drop the previous audio stream before starting the new stream.
2. **Graceful Shutdown:** Sending `PlaybackCommand::Shutdown` stops the decoder worker, pauses/drops the hardware audio sink, and releases OS device handles deterministically via Rust `Drop` implementations.
3. **Cross-Boundary Data Ownership:** Data crossing into Presentation (TUI or Flutter) must be owned value DTOs (`PlaybackSnapshot`, `VisualizerFrameDto`), never borrowed references into internal ring buffers or decoder structures.
