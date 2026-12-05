# SONAR S6.2 — Stage 2: Playback Orchestration Design

## 1. Architectural Role & Objective
The `PlaybackCoordinator` in `src/application/coordinator.rs` serves as the authoritative orchestrator linking the domain queue (`src/domain/queue/`), the domain playback state machine (`src/domain/playback/`), and the single hardware audio playback engine (`src/playback/controller.rs`).

Prior to S6.2, audio playback was triggered directly against file paths without an authoritative queue lifecycle. S6.2 introduces a structured application coordinator that guarantees:
1. **Single Playback Authority:** Exactly one `PlaybackController` instance governs the audio stream, ring buffer, decoder worker, and visualizer tap.
2. **Domain State Coherence:** The `PlaybackContext` domain finite state machine mirrors engine transitions synchronously.
3. **Deterministic Queue Navigation:** Non-wrapping navigation boundary rules (`next`, `previous`) prevent accidental looping.
4. **Autonomous Track Advancement:** Audio buffer drainage (`PlaybackState::Completed`) triggers automatic transition to the next queue track without requiring UI polling or external triggers.
5. **Safe Queue Mutation Under Playback:** Insertion, removal, reordering, and clearing while audio is actively playing execute deterministically without race conditions or playback interruption (unless the playing track is explicitly removed).

---

## 2. PlaybackCoordinator Subsystem Layout

```text
                    +---------------------------------------+
                    |          Flutter UI / CLI / TUI       |
                    +---------------------------------------+
                                       |
                                 (Bridge DTOs)
                                       v
                    +---------------------------------------+
                    |        BridgeService Actor Loop       |
                    |      (20ms Periodic Lifecycle Tick)    |
                    +---------------------------------------+
                                       |
                                       v
+-----------------------------------------------------------------------------------+
| PlaybackCoordinator (src/application/coordinator.rs)                              |
|                                                                                   |
| +---------------------------+ +----------------------+ +------------------------+ |
| | Domain Queue              | | Track Registry       | | PlaybackContext        | |
| | (QueueEntryId / Ordering) | | (HashMap<TrackId,T>) | | (FSM Transitions)      | |
| +---------------------------+ +----------------------+ +------------------------+ |
|               |                                                                   |
|               v                                                                   |
| +-------------------------------------------------------------------------------+ |
| | PlaybackController (Single Audio Execution Authority)                         | |
| | - DecoderWorker Pipeline                                                      | |
| | - SpscRingBuffer (Lock-free audio streaming)                                  | |
| | - CpalAudioSink / MockAudioSink                                               | |
| | - RingBufferMonitor (Sample metrics & drain detection)                        | |
| +-------------------------------------------------------------------------------+ |
+-----------------------------------------------------------------------------------+
```
---

## 3. Lifecycle Invariants & State Synchronization

### 3.1 Domain vs. Engine State Alignment
| Playback Domain State | Engine State | Description |
|---|---|---|
| `Empty` | `Stopped` | Queue is empty or no track has ever been loaded. |
| `Ready` | `Ready` | Track is loaded into the controller, sink is paused, ring buffer primed. |
| `Playing` | `Playing` | Audio sink is active, ring buffer reading to CPAL callback, decoder writing. |
| `Paused` | `Paused` | Audio sink is paused, stream position held. |
| `Stopped` | `Stopped` | Audio playback stopped, buffers reset, track cleared or idle. |
| `Error` | `Error` | Playback or decoding encountered an unrecoverable failure. |

### 3.2 Non-Wrapping Boundary Invariants
1. Calling `next()` when on the final entry (`can_advance() == false`):
   - Returns `Err(ApplicationError::NavigationBoundary)`.
   - Leaves active playback state unchanged.
2. Calling `previous()` when on the first entry (`can_retreat() == false`):
   - Returns `Err(ApplicationError::NavigationBoundary)`.
   - Leaves active playback state unchanged.
3. Autonomous stream completion (`Completed`) at the end of the queue:
   - Does **not** wrap to track 0.
   - Transitions `PlaybackContext` to `Stopped` via `PlaybackTransitionEvent::TrackFinished`.
   - Stops the audio controller.

### 3.3 Active Track Removal Invariants
1. Removing a track that is **not** currently playing preserves current playing identity and playback position uninterrupted.
2. Removing the **currently playing** track:
   - If a subsequent track exists in the queue: loads and begins playback of the new current entry.
   - If the removed track was the final entry but previous tracks exist: selects the new final entry, stops active audio, and sets domain context to `Ready`.
   - If the queue is emptied by removal: stops playback, clears engine state, and sets domain context to `Empty`.

---

## 4. Hardware Independence & Test Strategy
The coordinator accepts any implementation of `AudioSink` and custom decoders via `load_custom_entry()`. In automated tests (`tests/application_orchestration_tests.rs`), `MockAudioSink` and `DummyDecoder` allow deterministic sub-millisecond execution verification without physical audio hardware or OS audio service dependencies.