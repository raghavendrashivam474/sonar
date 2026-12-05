# SONAR S6.2 — Stage 2: Application Architecture & Orchestration Design

## 1. Architecture Overview

```
Flutter Presentation / CLI / TUI
|
(Bridge / DTO API)
|
v
Application Layer (src/application/)
+------------------------------------+
| PlaybackCoordinator |
| - Owns Domain Queue |
| - Owns PlaybackContext |
| - Orchestrates Playback Engine |
+------------------------------------+
| |
v v
Domain Queue PlaybackController
(Order & Identity) (Audio Execution)
```

## 2. PlaybackCoordinator Responsibilities
1. **Single Playback Authority Preservation:** Coordinates the canonical `PlaybackController`.
2. **Queue Management:** Enforces FIFO or index/id insertion, removal, reordering, and clearing.
3. **Queue Navigation:**
   - `play_entry(QueueEntryId)`: Selects entry, loads file/source, starts audio, updates `PlaybackContext`.
   - `next()`: Moves to next entry without wrapping. If none, stops cleanly.
   - `previous()`: Moves to previous entry without wrapping.
4. **Autonomous Track Advancement (Non-Wrapping):**
   - On tick/lifecycle update, if engine is `Completed`, coordinator triggers `next()`.
   - If next track exists, loads and plays.
   - If at queue end, transitions `PlaybackContext` to `Stopped`, preserves queue at final entry.
5. **Race Condition & Edge Case Protection:**
   - Removal of currently playing track: advances to next entry if available or stops if queue is emptied.
   - Rapid `next` / `previous` calls: ignores stale completion triggers using execution sequence tokens or state validation.
   - Realtime callback isolation: zero queue manipulation or disk I/O in the audio callback.
