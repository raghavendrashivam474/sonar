# SONAR S5 — Reference Project Technical Investigation

**Sprint:** S5 — Provider Feasibility & Hybrid Architecture Investigation  
**Phase:** 2 — Reference Project Technical Investigation  
**Date:** 2026-11-28  
**Author:** Junior Developer (S5 Engineering Brief)  

---

## 1. Executive Summary

This study evaluates two prominent open-source Rust music players that interact with YouTube Music:
1. **`ytm-rs`** (`grapedjuice/ytm-rs`) — A native graphical desktop client built with egui/eframe.
2. **`ytm-tui`** (`Pranab-kr/ytm-tui`) — A terminal user interface client built with Ratatui and `ytmapi-rs`.

The investigation was conducted to understand their architectural patterns, audio playback techniques, API integration models, licensing terms, and operational risks.

---

## 2. Technical Comparison Matrix

| Dimension | `ytm-rs` | `ytm-tui` | SONAR (Current Baseline) | SONAR (Target Direction) |
|---|---|---|---|---|
| **Repository** | `grapedjuice/ytm-rs` | `Pranab-kr/ytm-tui` | `raghavendrashivam474/sonar` | `raghavendrashivam474/sonar` |
| **Commit Inspected** | `db575675d7d9a33aadb47b321e6b16e16bc3a516` | `33d548eb5120422742ec681e3695d6aafa584394` | `99c54aacdcf1b594de906400286a27939ae97a47` (`v-0.0.4`) | Future S6+ |
| **License** | **GPL-3.0-only** ⚠️ | **MIT** ✅ | **MIT** ✅ | **MIT** ✅ |
| **Interface Style** | Native Desktop GUI (`egui`/`wgpu`) | Terminal TUI (`ratatui`/`crossterm`) | Terminal TUI (`ratatui`/`crossterm`) | Hybrid Shared Core (TUI first, Desktop future) |
| **Architecture Layout** | Monolithic crate + `[patch.crates-io]` | 4-member Cargo Workspace | Single crate, layered modules | Shared application core + frontend adapters |
| **Audio Playback Engine** | `rodio 0.22` + `symphonia` | External **`libmpv2`** (C FFI) | **Native Rust CPAL + Symphonia + SPSC** | **Preserve native Rust audio engine** |
| **PCM / FFT Access** | Custom CPU video decode | None (MPV manages hardware directly) | Direct PCM tap, Radix-2 FFT spectrum | Direct PCM tap, real-time spectrum |
| **Catalogue & Search API** | Reverse-engineered Innertube / `yt-dlp` | `ytmapi-rs 0.3.3` (Innertube) | None (Local files only) | Abstract `MusicProvider` service |
| **Authentication Flow** | Embedded Webview OAuth (`wry`) + Keyring | Browser cookie extraction / headers | None | Headless token / guest or OAuth |
| **Local Music Playback** | Not supported | Not supported | **Fully Supported** | **Hybrid (Local + Authorized Online)** |
| **Persistence / Cache** | System directories + config | `rusqlite 0.40` (SQLite DB) | None | Embedded SQLite / structured storage |

---

## 3. Deep Dive: `ytm-rs` (`grapedjuice/ytm-rs`)

### 3.1 Architectural Approach
- `ytm-rs` is a full graphical desktop client rendering with `egui`, `winit`, and `wgpu`.
- It attempts to be an all-in-one standalone client, bundling H.264 video decoding, AirPlay streaming (`mdns-sd`, `plist`, `chacha20poly1305`), Shazam audio fingerprint recognition (`realfft`), and system tray integrations.
- It relies heavily on local vendored patches (`[patch.crates-io]`) for `epaint`, `souvlaki`, and `winit` to work around upstream desktop windowing and MPRIS latency limitations.

### 3.2 Audio & Playback Strategy
- Uses `rodio` backed by `symphonia`.
- For YouTube stream acquisition, it dynamically invokes Node.js or embedded JavaScript runtimes (`rquickjs`) to execute deciphering scripts when extracting audio URLs.

### 3.3 License Analysis & Restrictions
- **License:** `GPL-3.0-only`.
- **Verdict for SONAR:** **Strict Incompatibility**. SONAR is licensed under the permissive `MIT` license. Under no circumstances may code, algorithms, or structural snippets from `ytm-rs` be copied into SONAR, as doing so would trigger copyleft obligations requiring relicensing SONAR under GPL-3.0.

---

## 4. Deep Dive: `ytm-tui` (`Pranab-kr/ytm-tui`)

### 4.1 Architectural Approach
- Uses a multi-crate Cargo workspace structure:
  - `crates/ytm-core`: Domain models, API client wrapping `ytmapi-rs`, SQLite database.
  - `crates/ytm-player`: Player trait wrapping `libmpv2`.
  - `crates/ytm-tui`: Ratatui UI components, image rendering in terminal (`ratatui-image`).
  - `crates/ytm-app`: Main application binary, CLI parsing with `clap`, event loop.
- Decouples UI events from async networking using `tokio` channels and background tasks.

### 4.2 Audio & Playback Strategy
- **Critical Finding:** `ytm-tui` **does not decode or render audio in Rust**. It binds directly to `libmpv2` (C bindings to `mpv`).
- MPV handles HTTP stream fetching, TLS negotiation, buffering, audio decoding, and OS audio output internally.
- **Why this is unsuitable for SONAR:**
  1. SONAR's core mission is a high-performance, native Rust audio engine.
  2. Relying on `libmpv2` introduces a heavy external C dynamic library dependency, breaking zero-dependency portability and cross-compilation on Windows WASAPI.
  3. `libmpv2` obscures raw PCM samples, making SONAR's real-time Radix-2 FFT spectrum analysis impossible.

---

## 5. Architectural Lessons & Takeaways for SONAR

### 5.1 What SONAR Should Adopt
1. **Workspace / Domain Layering:** The separation of domain models, playback abstraction, and presentation interfaces seen in `ytm-tui` validates SONAR's Phase 4 hybrid architecture design.
2. **Async Task Isolation:** Network and provider operations must run in background worker tasks (e.g. Tokio runtime or dedicated background threads), completely decoupled from the real-time audio thread and UI render loop.
3. **Structured Local Persistence:** Using an embedded database (like `rusqlite`) for caching search results, playlists, and track metadata is a proven pattern for hybrid offline/online libraries.

### 5.2 What SONAR Must Reject
1. **Delegating Audio to External Players (`libmpv2` / `mpv`):** SONAR must retain its application-owned S4 audio engine (`cpal` + `symphonia` + lock-free SPSC buffer).
2. **Vendored / Fragile Patch Dependencies:** SONAR must maintain clean, standard Cargo dependencies without vendored forks.
3. **Direct Code Copying:** All SONAR code must be written independently under the MIT license without GPL-3.0 contamination.
4. **Browser Session Scraping / Cookie Stealing:** Provider authentication must follow robust, headless-compatible, or legally authorized patterns rather than requiring users to manually extract browser cookies.

---

## 6. Phase 2 Exit Criteria Verification

| Exit Criterion | Status | Evidence |
|---|---|---|
| `ytm-rs` inspected & commit recorded | ✅ Complete | Commit `db575675` |
| `ytm-tui` inspected & commit recorded | ✅ Complete | Commit `33d548eb` |
| Licenses verified | ✅ Complete | `ytm-rs` is GPL-3.0; `ytm-tui` is MIT |
| Technical comparison completed | ✅ Complete | Section 2 comparison matrix |
| Reusable ideas identified | ✅ Complete | Section 5.1 |
| Unsuitable/risky approaches documented | ✅ Complete | Section 5.2 |