# SONAR — Platform Integration Contract (Desktop & Android)

**Document Version:** 1.0.0  
**Effective Sprint:** S6.0.2  
**Status:** Approved Specification  

---

## 1. Operating System Boundary Separation

The Platform Layer adapts OS-specific lifecycle and hardware events into standardized `AppCommand` invocations, ensuring core domain and audio logic contains zero platform-specific dependencies.

```
┌──────────────────────────────────────────────┐
│ Android Platform Layer │
│ (MediaSessionCompat, AudioFocus, Logcat) │
└──────────────────────┬───────────────────────┘
│ (AppCommand / Events)
▼
┌──────────────────────────────────────────────┐
│ SONAR Rust Core │
│ (ApplicationService, AudioEngine, Queue) │
└──────────────────────────────────────────────┘
```


---

## 2. Android Platform Contract (S6.6 Scope)

### 2.1 Audio Focus Lifecycle
- **Behavior:**
  - `AUDIOFOCUS_LOSS`: Dispatches `AppCommand::Pause`.
  - `AUDIOFOCUS_LOSS_TRANSIENT`: Dispatches `AppCommand::Pause`.
  - `AUDIOFOCUS_LOSS_TRANSIENT_CAN_DUCK`: Dispatches `AppCommand::SetVolume(ducked_volume)`.
  - `AUDIOFOCUS_GAIN`: Restores volume or dispatches `AppCommand::Play` (if paused due to transient loss).

### 2.2 Headphone & Bluetooth Routing (`ACTION_AUDIO_BECOMING_NOISY`)
- **Behavior:** When wired headphones or Bluetooth devices disconnect, Android broadcasts `BECOMING_NOISY`. The platform adapter must immediately dispatch `AppCommand::Pause` to prevent unintended loudspeaker playback.

### 2.3 Android MediaSession & Foreground Service
- **Notification Controls:** Play, Pause, Next, Previous, Seek.
- **Lockscreen Metadata:** Title, Artist, Album Art thumbnail.
- **Lifecycle:** Runs as an Android `ForegroundService` with `mediaPlayback` type to guarantee continuous audio rendering when screen is locked.

---

## 3. Desktop Platform Contract (S6.5 Scope)

- **Windows:** Integrates with `SystemMediaTransportControls` (SMTC) for hardware keyboard media keys (Play/Pause, Next, Prev).
- **Linux:** Exposes `org.mpris.MediaPlayer2.Player` via D-Bus for desktop shell integration.
- **macOS:** Integrates with `MPRemoteCommandCenter` and `MPNowPlayingInfoCenter`.
