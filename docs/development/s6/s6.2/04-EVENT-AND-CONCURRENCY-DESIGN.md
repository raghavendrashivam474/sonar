# SONAR S6.2 — Stage 2: Event & Concurrency Design

## 1. Concurrency Model & Thread Topologies

The SONAR architecture isolates audio execution from UI rendering and command dispatch across four distinct thread domains:

```text
+-----------------------------------------------------------------------------------------+
| THREAD DOMAINS                                                                          |
|                                                                                         |
| 1. Flutter UI Thread (Dart / Main)                                                      |
|    - Renders 60/120 FPS UI                                                              |
|    - Polls telemetry via FFI asynchronously (Non-blocking)                              |
|                                                                                         |
| 2. Bridge Actor Thread (sonar-bridge-coordinator)                                       |
|    - Owns PlaybackCoordinator                                                           |
|    - Processes crossbeam_channel messages (Add, Play, Next, Prev, Remove, Clear)        |
|    - 20ms periodic tick calls update_lifecycle() for autonomous track advancement       |
|                                                                                         |
| 3. Symphonia Decoder Thread (sonar-decoder-worker)                                      |
|    - Spawned per track load                                                             |
|    - Reads local audio file / container chunks                                          |
|    - Writes decoded f32 interleaved PCM samples into lock-free SPSC ring buffer           |
|    - Exits cleanly upon EOF or cancellation atomic flag                                 |
|                                                                                         |
| 4. CPAL Realtime Audio Render Callback Thread (OS High-Priority Audio Engine)           |
|    - High-priority OS audio thread callback (WASAPI / CoreAudio / ALSA)                 |
|    - Reads directly from lock-free SPSC ring buffer                                      |
|    - Zero allocation, zero locking, zero syscalls, zero logging                         |
|    - Passes rendered frames to lock-free visualizer tap                                 |
+-----------------------------------------------------------------------------------------+
```

---

## 2. Autonomous Track Advancement Protocol

### 2.1 The Stream Drain Detection Cycle
1. When the `DecoderWorker` reaches the end of the audio file, it writes an EOF signal to `RingBufferMonitor`.
2. As CPAL drains the remaining audio samples from `SpscRingBuffer`, the consumer callback decrements available samples.
3. Once all samples are played (`available == 0` and `eof == true`), `RingBufferMonitor::is_drained()` returns `true`.
4. The single audio `PlaybackController` sets internal state to `PlaybackState::Completed` and pauses the hardware sink.

### 2.2 Application Coordinator Lifecycle Interception
1. The `sonar-bridge-coordinator` actor thread executes a 20ms periodic timeout loop.
2. Every 20ms, it calls `PlaybackCoordinator::update_lifecycle()`.
3. `update_lifecycle()` queries `PlaybackController::snapshot()`.
4. If `state == PlaybackState::Completed`:
   * Checks if `queue.can_advance()` is `true`.
   * **If yes:** Invokes `queue.advance()`, resolves the next `Track`, loads the file into `PlaybackController`, transitions `PlaybackContext` to `Playing`, and initiates playback.
   * **If no (end of queue reached):** Invokes `PlaybackController::stop()`, transitions `PlaybackContext` via `PlaybackTransitionEvent::TrackFinished`, leaving the domain state cleanly `Stopped` without wrapping.

---

## 3. Realtime Audio Safety Invariants

To guarantee glitch-free, jitter-free audio under heavy queue operations:

1. **Realtime Audio Isolation:** The CPAL callback has zero knowledge of queue state, track metadata, heap allocations, mutexes, or bridge events.
2. **Lock-Free Communication:** Communication between the decoder worker, CPAL callback, and telemetry monitor uses atomic read/write pointers and lock-free SPSC queues.
3. **Queue Mutex Minimization:** The `PlaybackCoordinator` resides strictly on the single bridge actor thread. No mutex contention occurs between bridge requests because requests are serialized via `crossbeam_channel::bounded(64)`.
4. **Immediate Non-Blocking Bridge Queries:** State snapshots (`bridge_get_playback_snapshot`, `bridge_get_queue_snapshot`, `bridge_get_visualizer_frame`) are cached and return within microseconds.