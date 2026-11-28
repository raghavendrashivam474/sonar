# SONAR — Data Transfer Object (DTO) Specification

**Document Version:** 1.0.0  
**Effective Sprint:** S6.0.2  
**Status:** Approved Specification  

---

## 1. DTO Design Principles

All DTOs crossing the presentation boundary (TUI or Flutter Bridge) must:

1. Be owned, thread-safe value objects (`Clone`, `Send`, `Sync`).
2. Contain zero internal engine pointers or hardware handles.
3. Be serializable and version-stable.

---

## 2. Core DTO Definitions

### 2.1 `TrackDto`

```rust
pub struct TrackDto {
    pub id: String,
    pub title: String,
    pub artist: String,
    pub album: Option<String>,
    pub duration_ms: u64,
    pub uri: String,
    pub provider_id: String,
}
```

### 2.2 `PlaybackSnapshotDto`

```rust
pub struct PlaybackSnapshotDto {
    pub state: String, // "Empty" | "Loading" | "Ready" | "Playing" | "Paused" | "Stopped" | "Completed" | "Error"
    pub current_track: Option<TrackDto>,
    pub elapsed_ms: u64,
    pub total_duration_ms: Option<u64>,
    pub volume: f32,
    pub is_muted: bool,
    pub device_name: String,
    pub underrun_count: u64,
}
```

### 2.3 `QueueItemDto`

```rust
pub struct QueueItemDto {
    pub index: usize,
    pub track: TrackDto,
    pub is_active: bool,
}
```

### 2.4 `VisualizerFrameDto`

```rust
pub struct VisualizerFrameDto {
    pub magnitudes: Vec<f32>, // 64 normalized magnitude bars (0.0..=1.0)
    pub timestamp_ms: u64,
}
```

### 2.5 `PlaybackErrorDto`

```rust
pub struct PlaybackErrorDto {
    pub code: String,
    pub message: String,
    pub recoverable: bool,
}
```