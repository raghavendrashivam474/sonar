# ADR-0006: Shared Application Core, Queue Management, and Provider Abstraction Boundary

- **Status:** Proposed (for S6 implementation)
- **Date:** 2026-11-28
- **Sprint:** S5 — Provider Feasibility & Hybrid Architecture Investigation
- **Deciders:** Engineering Team / Lead Architect

---

## 1. Context & Problem Statement

Through Sprints S1–S4, SONAR established a high-performance audio engine capable of:
- Discovering CPAL/WASAPI audio devices (`src/audio/`)
- Demuxing and decoding local audio files via Symphonia (`src/decoder/`)
- Sample-rate resampling, channel mixdown, and lock-free SPSC ring buffering (`src/pipeline/`)
- Real-time WASAPI output rendering with atomic volume/mute controls (`src/output/`)
- Radix-2 FFT spectrum analysis (`src/visualization/`)
- Interactive terminal UI rendering via Ratatui (`src/tui/`)

However, the current system is tightly coupled at the presentation entry point:
1. `src/cli/commands.rs::execute_play()` serves as the composition root, directly instantiating `PlaybackController`, loading a single `PathBuf`, and passing ownership of the controller to `run_app()`.
2. There is no intermediate **Application Layer** to manage multi-track playback queues, playlists, track metadata indexing, or catalogue search.
3. The playback engine accepts only single local file paths (`PlaybackCommand::Load(PathBuf)`). There is no provider-neutral representation for online music sources (e.g., Jamendo, Internet Archive) or future desktop GUI frontends (e.g., Tauri/Slint).

If we directly add online search and streaming code into `src/cli/` or `src/tui/`, we will tightly couple network I/O to the terminal interface, making a future desktop GUI impossible to build without duplicating application logic.

---

## 2. Decision Drivers

- **Frontend Agility:** The Terminal UI and a future Desktop GUI must execute the exact same playback, queue, search, and library logic without code duplication.
- **Provider Neutrality:** The system must treat local files and legal online streams (Jamendo, Archive.org) through a single unified contract (`MusicProvider`).
- **Audio Engine Preservation:** Zero modifications to the real-time audio thread, CPAL callback, lock-free SPSC buffer, and Symphonia decoding pipeline.
- **Minimal Disruption:** Avoid an uncontrolled multi-crate workspace split until the domain models and service interfaces are proven in S6.

---

## 3. Considered Options

- **Option 1: Retain Current Monolithic CLI Composition (No Change)**
  - *Pros:* Zero refactoring overhead.
  - *Cons:* Fails to support queues, search, multi-provider routing, or desktop interfaces.
- **Option 2: Immediate Multi-Crate Workspace Split (e.g., `sonar-core`, `sonar-player`, `sonar-tui`, `sonar-desktop`)**
  - *Pros:* Hard compiler-enforced crate boundaries.
  - *Cons:* Premature workspace fragmentation; increases CI/build overhead before domain interfaces stabilize.
- **Option 3: In-Crate Layered Architecture (Shared Application Core Boundary)**
  - *Pros:* Introduces `src/app/` (ApplicationService, Command/Query/Event dispatch, Queue) and `src/provider/` (`MusicProvider` trait, Local & Jamendo providers) within the existing crate. Completely decouples TUI and future Desktop frontends from the audio engine while preserving 100% of S1–S4 code.
  - *Cons:* Requires disciplined module boundaries.

---

## 4. Decision Outcome

**Chosen Option: Option 3 (In-Crate Layered Architecture / Outcome B).**

We will introduce a formal **Shared Application Core** in S6 consisting of:
1. **Domain Models (`src/domain/`):** `Track`, `TrackUri`, `PlaybackQueue`, `Playlist`.
2. **Application Service (`src/app/`):** `ApplicationService` exposing `dispatch(AppCommand)` and `query(AppQuery)` for UI frontends.
3. **Provider Boundary (`src/provider/`):** `MusicProvider` trait with `LocalMusicProvider` (migrating existing S4 file loading) and `JamendoMusicProvider` (legal online streaming).
4. **Stream Resolver (`src/stream/`):** Bridge converting stream sources to `Box<dyn AudioDecoder>` for the existing `PlaybackController::load_custom()`.

---

## 5. Architectural Contracts

### 5.1 Provider Contract
```rust
#[async_trait]
pub trait MusicProvider: Send + Sync {
    fn id(&self) -> &str;
    fn capabilities(&self) -> ProviderCapabilities;
    async fn search(&self, query: &str) -> Result<Vec<Track>, ProviderError>;
    async fn resolve_stream(&self, uri: &TrackUri) -> Result<AudioStreamSource, ProviderError>;
}
```

### 5.2 Application Facade Contract

```rust
pub struct ApplicationService {
    queue: Arc<RwLock<PlaybackQueue>>,
    controller: Arc<Mutex<PlaybackController>>,
    providers: Arc<ProviderRegistry>,
    event_tx: broadcast::Sender<AppEvent>,
}

```

---

## 6. Consequences & Compatibility

* **Positive:**
* Enables full queue management (Next, Previous, Enqueue, Shuffle, Repeat).
* Enables legal online music streaming via Jamendo without touching CPAL audio rendering.
* Allows future Desktop UI to bind directly to `ApplicationService`.
* 100% backward compatible with existing `sonar play <FILE>` and diagnostics commands.


* **Negative / Risks:**
* Introduces `tokio` (minimal features) for background provider requests.


* **Mitigation:**
* Async runtimes remain confined to background worker threads; the CPAL audio callback and SPSC ring buffer remain 100% synchronous, atomic, and lock-free.



```