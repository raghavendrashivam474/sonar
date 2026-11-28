# SONAR S5 — Engineering & Architectural Risk Register

**Sprint:** S5 — Provider Feasibility & Hybrid Architecture Investigation  
**Phase:** 6 — Sprint Deliverables Completion  
**Date:** 2026-11-28  
**Author:** Junior Developer (S5 Engineering Brief)  

---

## 1. Executive Summary

This risk register captures all identified technical, legal, operational, architectural, and security risks associated with evolving SONAR from a single-file terminal player into a hybrid music platform.

Each risk is categorized, assigned a likelihood/impact score, and paired with an actionable mitigation strategy and responsible workstream.

---

## 2. Risk Classification Matrix

| Risk ID | Category | Description | Probability | Impact | Severity | Mitigation Strategy | Workstream Owner |
|---|---|---|---|---|---|---|---|
| **RSK-001** | Legal / Policy | Direct YouTube audio stream extraction violates Google ToS and risks repository takedown. | High | High | **CRITICAL** | Reject unofficial YouTube stream extraction as core provider. Adopt Jamendo / Internet Archive for legal streaming. | Architecture / Legal |
| **RSK-002** | Legal / DRM | Reverse-engineering encrypted Spotify/Apple streams breaches DMCA §1201 anti-circumvention. | High | High | **CRITICAL** | Strict prohibition on DRM decryption; limit commercial providers (Spotify) to metadata search only. | Security / Core |
| **RSK-003** | Realtime Safety | Leaking async networking or HTTP requests into the CPAL audio callback causes audio dropouts/stutters. | Low | High | **HIGH** | Strict physical thread isolation: network I/O in Tokio worker threads; real-time audio thread touches lock-free SPSC buffer only. | Audio Engine |
| **RSK-004** | Architecture | Premature multi-crate workspace split creates build complexity and CI maintenance overhead. | Medium | Medium | **MEDIUM** | Follow Outcome B: implement layered modules (`src/domain/`, `src/app/`, `src/provider/`) in-crate for S6 before splitting. | Architecture |
| **RSK-005** | Network I/O | HTTP stream network jitter or packet loss starves the audio decoder, causing underrun glitches. | High | Medium | **HIGH** | Implement bounded HTTP chunk pre-buffering in `HttpStreamDecoder` before feeding the SPSC ring buffer. | Services / Stream |
| **RSK-006** | Licensing | Copying code or algorithms from GPL-3.0 reference projects (`ytm-rs`) contaminates SONAR's MIT license. | Low | High | **HIGH** | Zero code copying policy; all SONAR code written independently under MIT. License checks in CI. | Governance |
| **RSK-007** | Security | Committing API keys, client secrets, or user tokens into Git history. | Low | High | **HIGH** | Use OS keyring (`keyring-rs`) or environment variables for developer keys; exclude credentials via `.gitignore`. | Security |
| **RSK-008** | UX / Latency | Blocking the 30 FPS terminal UI render loop with synchronous provider network requests. | Medium | Medium | **MEDIUM** | All provider calls executed asynchronously with mpsc event dispatch back to the UI thread. | Presentation / TUI |
| **RSK-009** | Maintenance | Upstream provider REST API schema changes break catalogue search or stream URL resolution. | Medium | Low | **LOW** | Model providers behind versioned `MusicProvider` adapters with automated integration smoke tests. | Services / Provider |
| **RSK-010** | Release / Tag | Tag `v-0.0.4` remote publication discrepancy leads to inconsistent release baseline. | Low | Low | **LOW** | Documented baseline state in `S5_BASELINE_REPORT.md`; tag publication handled deliberately in future release sprint. | DevOps / Release |

---

## 3. High-Priority Risk Deep Dives & Action Plans

### 3.1 RSK-001 & RSK-002: Legal & DRM Compliance
- **Root Cause:** Third-party music platforms (YouTube, Spotify, Apple Music) encrypt streams or explicitly prohibit independent stream extraction.
- **Action Plan:** Establish clear boundaries in S6:
  - Stream-capable providers: `LocalMusicProvider` (Local FS), `JamendoMusicProvider` (Creative Commons), `InternetArchiveProvider` (Public Domain).
  - Metadata-only providers: `SpotifyMetadataProvider` (Search/Playlists).

### 3.2 RSK-003: Real-Time Audio Engine Integrity
- **Root Cause:** Introducing network streams must not degrade WASAPI buffer performance.
- **Action Plan:** Maintain the 4-tier threading hierarchy:
  1. Real-time Audio Callback (Highest priority, lock-free, zero alloc).
  2. Decoder Worker Thread (Background priority, Symphonia decoding + ring buffer write).
  3. Network Fetch Worker (Tokio async task, pre-buffering network chunks into memory/temp cache).
  4. Presentation Thread (Ratatui 30 FPS event loop).

---

## 4. Phase 6 Risk Register Exit Criteria Verification

| Exit Criterion | Status | Evidence |
|---|---|---|
| Comprehensive risk matrix completed | ✅ Complete | Section 2 (10 categorized risks) |
| Severity scores and mitigations assigned | ✅ Complete | Section 2 |
| Critical legal & real-time risks deep-dived | ✅ Complete | Section 3 |