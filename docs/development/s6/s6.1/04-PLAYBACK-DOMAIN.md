# SONAR — S6.1 Playback Domain Specification

**Sprint:** S6.1 — Domain Models & Queue Foundation  
**Module:** `src/domain/playback`  

---

## 1. Domain States & Engine Reconciliation

| Pure Domain State | Semantic Meaning | Engine Equivalent (`crate::playback::PlaybackState`) |
|---|---|---|
| `Empty` | No track loaded or selected. | `PlaybackState::Empty` |
| `Ready` | Track selected and initialized; audio not rendering. | `PlaybackState::Ready` / `PlaybackState::Loading` |
| `Playing` | Active playback stream rendering audio. | `PlaybackState::Playing` |
| `Paused` | Output suspended; playback position preserved. | `PlaybackState::Paused` |
| `Stopped` | Output terminated; stream position reset. | `PlaybackState::Stopped` / `PlaybackState::Completed` |

---

## 2. Invariants & Transition Rules

1. **Context Invariants**:
   - In `Empty`, `current_track` must be `None`.
   - In `Ready`, `Playing`, `Paused`, `Stopped`, `current_track` must be `Some(TrackId)`.
2. **Deterministic Transitions**:
   - `Play` is forbidden from `Empty`.
   - `Pause` is forbidden unless actively `Playing`.
   - `TrackSelected(TrackId)` safely resets context to `Ready` with the new track.
   - `TrackUnloaded` resets context to `Empty` with `current_track = None`.
3. **Single Playback Authority**:
   - The domain model validates transitions and tracks logical state.
   - Hardware stream lifecycle remains governed solely by `crate::playback::PlaybackController`.