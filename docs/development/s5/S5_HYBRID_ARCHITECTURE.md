# SONAR S5 — Hybrid Architecture & Shared Application Core Design

**Sprint:** S5 — Provider Feasibility & Hybrid Architecture Investigation  
**Phase:** 4 — Hybrid Architecture Design  
**Date:** 2026-11-28  
**Author:** Junior Developer (S5 Engineering Brief)  

---

## 1. Executive Summary & Architectural Vision

**SONAR: Build once. Experience everywhere.**

The goal of this architectural blueprint is to define the structure, interfaces, domain models, and service boundaries that will transform SONAR from a single-file terminal player into a **hybrid, multi-provider music platform**.

Key Design Principles:
1. **Shared Application Core:** 100% of playback coordination, queue management, provider routing, and library logic resides in a frontend-independent Application Core.
2. **Presentation Agility:** The Terminal UI (Ratatui/Crossterm) is the first-class client. Future Desktop frontends (Tauri, Slint, or iced) can bind directly to the shared Application Core without duplicating business logic.
3. **Provider Neutrality:** The core system interacts with music catalogues exclusively via the `MusicProvider` abstraction. Local files and online streams are unified under canonical Uniform Resource Identifiers (`sonar://...`).
4. **Zero-Compromise Audio Engine:** The high-performance S1–S4 audio engine (`cpal`, `symphonia`, lock-free SPSC ring buffer, Radix-2 FFT) remains untouched and strictly isolated from network I/O and UI latency.

---

## 2. Layered System Architecture

```mermaid
flowchart TD
    subgraph PresentationLayer ["1. Presentation Layer (Pluggable Frontends)"]
        CLI["CLI Commands\n(play, search, doctor, inspect)"]
        TUI["Terminal UI (Ratatui / Crossterm)\n(30 FPS Render Loop & Keybinds)"]
        Desktop["Future Desktop GUI\n(Tauri / Slint / egui Frontend)"]
    end

    subgraph AppLayer ["2. Application Layer (Shared Application Core)"]
        AppService["ApplicationService\n(Facade & Command Coordinator)"]
        CmdBus["Command Dispatcher\n(Play, Pause, Enqueue, Next, Seek)"]
        QueryService["Query Service\n(GetQueue, GetPlaybackState, Search)"]
        EventBus["Event Bus\n(TrackChanged, StateUpdated, SearchFinished)"]
    end

    subgraph DomainLayer ["3. Domain Layer (Pure Business Models)"]
        Track["Track & TrackId\n(Local URI / Remote URI)"]
        Queue["Playback Queue\n(History, Active, Next, Shuffle/Repeat)"]
        Playlist["Playlist & Album Models"]
        PlaybackStateModel["Playback State & Metrics"]
    end

    subgraph ServiceLayer ["4. Services & Provider Infrastructure"]
        ProviderRegistry["MusicProviderRegistry\n(Capability-based Dispatch)"]
        LocalProvider["LocalMusicProvider\n(Symphonia Local Demuxer)"]
        JamendoProvider["JamendoMusicProvider\n(REST API + Legal CC Streams)"]
        ArchiveProvider["ArchiveOrgProvider\n(Live Concerts & FLAC Streams)"]
        StreamResolver["StreamResolver & Cache\n(HTTP Stream -> AudioDecoder)"]
    end

    subgraph AudioEngineLayer ["5. Audio Engine Subsystem (Protected S1-S4 Core)"]
        PlaybackCtrl["PlaybackController\n(State Machine & Worker Spawner)"]
        DecoderWorker["DecoderWorker\n(Background Thread)"]
        PcmAdapt["PcmAdapter\n(Resampler & Mixdown)"]
        RingBuf["Bounded SPSC Ring Buffer\n(Lock-free 250ms Audio Buffer)"]
        AudioSink["CpalAudioSink\n(WASAPI Realtime Output Stream)"]
        FFT["SpectrumAnalyzer\n(Radix-2 FFT 24 Frequency Bars)"]
    end

    %% Presentation -> App Layer
    CLI -->|dispatches commands| AppService
    TUI -->|dispatches commands| AppService
    TUI -->|subscribes to events| EventBus
    Desktop -->|dispatches commands| AppService
    Desktop -->|subscribes to events| EventBus

    %% App Layer -> Domain & Services
    AppService --> CmdBus
    AppService --> QueryService
    AppService --> EventBus
    CmdBus --> Queue
    CmdBus --> ProviderRegistry
    CmdBus --> PlaybackCtrl

    %% Services -> Providers
    ProviderRegistry --> LocalProvider
    ProviderRegistry --> JamendoProvider
    ProviderRegistry --> ArchiveProvider
    ProviderRegistry --> StreamResolver

    %% StreamResolver / Local -> Audio Engine
    LocalProvider -->|FileDecoder| PlaybackCtrl
    StreamResolver -->|HttpStreamDecoder| PlaybackCtrl

    %% Audio Engine Internal Flow (Unmodified S4)
    PlaybackCtrl --> DecoderWorker
    DecoderWorker --> PcmAdapt
    PcmAdapt --> RingBuf
    PcmAdapt -.->|mono tap| FFT
    RingBuf -.->|lock-free callback| AudioSink
```

## 3. Domain Model Specifications

### 3.1 Canonical Uniform Resource Identifiers (`TrackUri`)

Tracks are uniquely identified across providers using structured URI schemes:

* `sonar://local/C:/Music/Album/song.flac` (Local filesystem track)
* `sonar://jamendo/track/1884920` (Jamendo online CC track)
* `sonar://archive/details/gd77-05-08.sbd/track01.flac` (Internet Archive live stream)

### 3.2 Pure Domain Types

```rust
/// Canonical Track representation in SONAR.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Track {
    pub uri: TrackUri,
    pub title: String,
    pub artist: String,
    pub album: Option<String>,
    pub duration: Option<Duration>,
    pub track_number: Option<u32>,
    pub source_provider: String,
    pub stream_format: Option<PcmFormatHint>,
}

/// Dynamic playback queue managing ordered track execution.
#[derive(Debug, Clone, Default)]
pub struct PlaybackQueue {
    history: Vec<Track>,
    current: Option<Track>,
    upcoming: VecDeque<Track>,
    repeat_mode: RepeatMode,
    shuffle_enabled: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum RepeatMode {
    #[default]
    Off,
    RepeatAll,
    RepeatOne,
}

```

---

## 4. Application Layer Contracts (Command / Query / Event)

### 4.1 Application Commands

```rust
pub enum AppCommand {
    // Playback controls
    Play,
    Pause,
    TogglePlayPause,
    Stop,
    NextTrack,
    PreviousTrack,
    Seek(Duration),
    SetVolume(f32),
    ToggleMute,
    
    // Queue & Track management
    PlayTrack(Track),
    EnqueueTrack(Track),
    EnqueueNext(Track),
    RemoveFromQueue(usize),
    ClearQueue,
    SetShuffle(bool),
    SetRepeat(RepeatMode),
    
    // Provider & Catalogue search
    Search { query: String, provider: Option<String> },
    LoadPlaylist(PlaylistUri),
    
    // Lifecycle
    Shutdown,
}

```

### 4.2 Application Queries

```rust
pub struct AppQueries<'a> {
    pub fn current_playback_state(&self) -> PlaybackSnapshot;
    pub fn current_queue(&self) -> &PlaybackQueue;
    pub fn active_track(&self) -> Option<&Track>;
    pub fn search_results(&self) -> &[SearchResultItem];
    pub fn available_providers(&self) -> Vec<ProviderInfo>;
}

```

### 4.3 Application Events

```rust
#[derive(Debug, Clone)]
pub enum AppEvent {
    PlaybackStateChanged(PlaybackState),
    TrackStarted(Track),
    TrackFinished(Track),
    QueueUpdated,
    VolumeChanged(f32, bool),
    SearchCompleted { query: String, results_count: usize },
    ErrorOccurred { context: String, error_message: String },
}

```

---

## 5. Music Provider Abstraction (`MusicProvider` Trait)

```rust
use async_trait::async_trait;

#[derive(Debug, Clone, Copy)]
pub struct ProviderCapabilities {
    pub can_search: bool,
    pub can_browse_albums: bool,
    pub can_fetch_metadata: bool,
    pub can_stream_pcm: bool,
}

pub enum AudioStreamSource {
    LocalFile(PathBuf),
    DirectHttpStream { url: String, expires_at: Option<SystemTime> },
    MemoryBuffer(Vec<u8>),
}

#[async_trait]
pub trait MusicProvider: Send + Sync {
    fn id(&self) -> &str;
    fn display_name(&self) -> &str;
    fn capabilities(&self) -> ProviderCapabilities;
    
    // Catalogue search & discovery
    async fn search(&self, query: &str, limit: usize) -> Result<Vec<Track>, ProviderError>;
    async fn get_track_metadata(&self, uri: &TrackUri) -> Result<Track, ProviderError>;
    
    // Playback stream acquisition
    async fn resolve_stream_source(&self, uri: &TrackUri) -> Result<AudioStreamSource, ProviderError>;
}

```

---

## 6. Audio Engine Integration & Preservation

The crucial engineering requirement is that the Audio Engine does not know about network providers, and the network providers do not know about CPAL or WASAPI.

### The Bridge: `StreamResolver` & `HttpStreamDecoder`

When an online track (`sonar://jamendo/track/123`) is played:

1. `ApplicationService` asks `JamendoMusicProvider` to resolve the track's stream source.
2. The provider returns `AudioStreamSource::DirectHttpStream { url: "https://...mp3" }`.
3. `StreamResolver` opens a buffered HTTP streaming reader (`HttpStreamDecoder`) implementing Symphonia's `MediaSource` and SONAR's `AudioDecoder` trait.
4. `PlaybackController.load_custom(Box::new(http_decoder), sink)` is invoked.
5. The existing `DecoderWorker` reads chunks from the HTTP decoder, adapts them via `PcmAdapter`, and feeds the existing lock-free SPSC ring buffer.

> **Result:** WASAPI audio output and FFT spectrum visualizer operate identically with zero modifications to the core engine.

---

## 7. Frontend Decoupling (TUI & Future Desktop)

```text
+-------------------------------------------------------------+
|                      User Actions                           |
+-------------------------------------------------------------+
        |                                             |
   (Terminal TUI)                             (Desktop App)
  Ratatui / Crossterm                           Tauri / Slint
        |                                             |
        +----------------------+----------------------+
                               |
                               v
               app_service.dispatch(AppCommand)
                               |
            +------------------+------------------+
            |                                     |
            v                                     v
    [Updates Domain State]              [Notifies Event Subscribers]
   - Queue modified                    - EventBus.publish(AppEvent)
   - PlaybackController.play()                 |
            |                                  +---> TUI redraws
            v                                  +---> Desktop UI redraws
    [Audio Engine Renders]

```

Neither the TUI nor the Desktop UI interacts with Symphonia, CPAL, or HTTP sockets directly. Both frontends are pure renderers and event dispatches against `ApplicationService`.

---

## 8. Phase 4 Exit Criteria Verification

| Exit Criterion | Status | Evidence |
| --- | --- | --- |
| Target hybrid architecture documented | ✅ Complete | Section 2 (System diagram & layers) |
| Application-layer boundary & contracts defined | ✅ Complete | Section 4 (Commands, Queries, Events) |
| Domain model specifications defined | ✅ Complete | Section 3 (Track, Queue, TrackUri) |
| `MusicProvider` abstraction specified | ✅ Complete | Section 5 (`MusicProvider` trait) |
| S1–S4 audio engine preservation explained | ✅ Complete | Section 6 (Decoder bridge) |
| TUI / Desktop frontend independence proven | ✅ Complete | Section 7 (Frontend decoupling flow) |

```