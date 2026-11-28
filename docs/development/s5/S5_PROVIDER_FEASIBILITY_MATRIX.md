# SONAR S5 — Music Provider Feasibility Matrix

**Sprint:** S5 — Provider Feasibility & Hybrid Architecture Investigation  
**Phase:** 3 — Music Provider Feasibility Investigation  
**Date:** 2026-11-28  
**Author:** Junior Developer (S5 Engineering Brief)  

---

## 1. Executive Summary

This document evaluates candidate online music providers and local library mechanisms against SONAR's technical architecture, legal constraints, audio engine compatibility, and long-term distribution viability.

Each candidate is evaluated across five distinct operational dimensions:
- **Discovery:** Catalogue search and browsing.
- **Metadata:** Rich track, album, artist, and playlist inspection.
- **Authorisation:** Token, API key, or OAuth user permissions.
- **Playback:** Technical and legal ability to feed raw audio streams into SONAR's native Rust CPAL/SPSC playback engine.
- **Distribution:** Sustainability of distributing SONAR binaries to end users without violating terms or copyright laws.

---

## 2. Provider Evaluation Matrix

| Evaluation Criterion | Local File Provider | YouTube Music (Unofficial Innertube) | Official YouTube Data API v3 | Spotify Developer Platform | Apple Music (MusicKit) | Jamendo Music (Creative Commons) | Internet Archive (Open Audio) |
|---|---|---|---|---|---|---|---|
| **Catalogue Discovery** | Supported (Local FS) | Supported (Reverse-engineered) | Supported (Search API) | Supported (Web API) | Supported (Catalog API) | Supported (REST API) | Supported (Metadata API) |
| **Metadata Access** | Supported (ID3/Vorbis tags) | Supported (Full metadata) | Supported (Snippets/Details) | Supported (Rich metadata) | Supported (High quality) | Supported (CC Metadata) | Supported (Archival metadata) |
| **User Authorization** | Supported (Local OS permissions) | High Risk (Cookie extraction / Webview) | Supported (OAuth 2.0 / API Key) | Supported (OAuth 2.0 PKCE) | Restricted (Apple Developer Key + Token) | Supported (Client ID) | Supported (Open access / anonymous) |
| **Independent PCM Audio Playback** | **Supported** (Symphonia decodes WAV/FLAC/MP3/OGG) | **High Risk / Restricted** (Direct stream extraction violates ToS; signature deciphering fragile) | **Unsupported** (Terms strictly prohibit audio extraction; requires official player) | **Unsupported** (Official API offers only 30s previews; Full playback requires librespot / DRM bypass) | **Unsupported** (Playback restricted to MusicKit Web SDK / AVPlayer; FairPlay DRM) | **Supported** (Direct legal MP3/OGG stream URLs permitted under CC license) | **Supported** (Direct legal public domain stream URLs) |
| **Official SDK / Web View Required?** | No | No (Direct HTTP streams) | Yes (IFrame / Webview) | Yes (Web Playback SDK) | Yes (MusicKit JS) | No (Direct HTTP streams) | No (Direct HTTP streams) |
| **Authentication Complexity** | Zero (Local disk) | High (Fragile session tokens) | Medium (Google OAuth) | Low/Medium (Standard OAuth) | High (MusicKit developer tokens) | Low (Static Client ID) | Zero (Anonymous) |
| **Free-Tier Availability** | Unlimited | Ad-supported streams | Quota-based API calls | Search only (No full playback on free tier) | Requires paid Apple Music subscription | Free access for non-commercial | Free public domain |
| **Rate Limits & API Stability** | None | Fragile (Endpoints change without notice; IP blocks) | Strict daily quota (10,000 units/day) | Generous rolling rate limits | Standard developer quotas | Generous REST rate limits | High capacity |
| **Background & Offline Playback** | Fully Supported | Fragile (URLs expire in ~6 hours) | Prohibited by Terms of Service | Prohibited by Web API terms | Restricted to native Apple apps | Fully Supported | Fully Supported |
| **Commercial / Redistribution Viability** | Supported (MIT) | High Legal Risk | Restricted (Strict branding requirements) | Commercial restrictions apply | Commercial restrictions apply | Supported (Attribution required) | Supported (Public domain / CC) |
| **Rust Ecosystem Integration** | Native (`std::fs` + `symphonia`) | Requires `reqwest` + `serde` + `ytmapi-rs` | Requires `google-apis-common` / `reqwest` | Requires `rspotify` | Requires custom REST wrapper | Requires simple `reqwest` client | Requires simple `reqwest` client |
| **Overall Feasibility Rating** | **TIER 1 — PRODUCTION ASSET** | **TIER 3 — HIGH RISK / TECHNICAL EXPERIMENT ONLY** | **UNSUITABLE FOR INDEPENDENT ENGINE** | **UNSUITABLE FOR RAW STREAMING** | **UNSUITABLE FOR RAW STREAMING** | **TIER 1 — VIABLE LEGAL PROVIDER** | **TIER 1 — VIABLE OPEN PROVIDER** |

---

## 3. Detailed Provider Feasibility Assessments

### 3.1 Local Filesystem Provider (`sonar://local`)
- **Feasibility:** **Supported & Operational (100% Viable)**
- **Technical Mechanism:** Symphonia demuxing from `std::fs::File`, streamed through `PcmAdapter` to lock-free SPSC buffer.
- **Legal Status:** Zero external legal risk. User owns or provides the local files.
- **Architectural Role:** The foundational reference implementation of the `MusicProvider` trait.

### 3.2 YouTube Music Unofficial Integration (`ytmapi-rs` / Innertube)
- **Feasibility:** **High Risk / Unofficial**
- **Discovery & Metadata:** Excellent. Returns comprehensive tracks, albums, artist hierarchies, and search suggestions.
- **Playback Stream Acquisition:** Fragile. Audio streams are acquired by extracting format endpoints or running signature deciphering scripts. URLs typically expire within 6 hours.
- **Legal & Operational Risk:** Violates YouTube Terms of Service (§5.1, audio separation and downloading prohibitions). Google frequently updates Innertube endpoints, breaking third-party clients and causing IP rate-limiting or captchas.
- **Recommendation:** **Do not make core product dependent on unofficial YouTube stream extraction.** If investigated further, it must remain behind an isolated, optional plugin boundary.

### 3.3 Official YouTube Data API v3 & Embedded Player
- **Feasibility:** **Incompatible with Native Audio Engine**
- **Findings:** While the Data API v3 allows compliant search and metadata retrieval under developer quotas, the Developer Terms of Service explicitly prohibit separating audio from video and prohibit feeding audio streams into independent decoders. Playback must be rendered within an official YouTube IFrame or web player, which cannot feed raw PCM samples into SONAR's CPAL/WASAPI sink or Radix-2 FFT spectrum visualizer.

### 3.4 Spotify Developer Platform (`rspotify` / Web API)
- **Feasibility:** **Restricted to Metadata Only**
- **Discovery & Metadata:** World-class REST API with rich artist graphs, album art, and user playlists.
- **Playback Limitations:** The official Spotify Web API only provides 30-second low-bitrate MP3 preview clips for select tracks. Full track streaming is gated behind Widevine DRM and Spotify's proprietary Spirc protocol (which reverse-engineering tools like `librespot` implement, but which violates Spotify Terms of Service).
- **Recommendation:** Spotify is an exceptional candidate for **Metadata & Playlist Search**, but cannot legally provide raw audio streams for SONAR's playback engine.

### 3.5 Jamendo Music Platform (Creative Commons / Open Access)
- **Feasibility:** **Supported & Legally Permitted (Tier 1 Online Provider)**
- **Discovery & Metadata:** Provides a clean, well-documented REST API covering over 600,000 independent tracks, full album metadata, genres, and artist profiles.
- **Playback Authorisation:** Official API permits direct MP3 (128kbps / 320kbps) and OGG audio stream streaming for non-commercial applications using a free developer Client ID.
- **Audio Engine Integration:** Stream URLs can be streamed via HTTP into Symphonia decoders, completely preserving SONAR's native CPAL output and FFT visualizer.
- **Recommendation:** **Prime candidate for S6 initial legal online music streaming provider.**

### 3.6 Internet Archive Audio (Live Music Archive / Public Domain)
- **Feasibility:** **Supported & Legally Permitted (Tier 1 Open Provider)**
- **Discovery & Metadata:** Comprehensive metadata API covering millions of live concert recordings, public domain historical audio, and open audiobooks.
- **Playback Authorisation:** Open access, direct VBR MP3 and FLAC download/stream URLs.
- **Audio Engine Integration:** 100% compatible with Symphonia HTTP streaming and SONAR audio pipeline.
- **Recommendation:** Excellent secondary open provider for lossless/live recordings.

---

## 4. Synthesis & Recommendations for S6 Implementation

1. **Adopt a Multi-Provider Hybrid Architecture:**
   - The application core must treat local music and online music through a unified, provider-neutral abstraction: `MusicProvider`.
2. **Prioritize Legally Sustainable Online Providers First:**
   - S6 should implement `LocalMusicProvider` (migrating existing S4 functionality into the provider interface) and `JamendoMusicProvider` / `InternetArchiveProvider` as the first online streaming integrations.
3. **Decouple Metadata Providers from Stream Providers:**
   - Allow rich metadata search (e.g., Spotify metadata or MusicBrainz) to coexist with authorized stream sources (local files, Creative Commons streams).
4. **Isolate Fragile/Unofficial Providers Behind Optional Features:**
   - Unofficial integrations (like Innertube) must never be hard-coded into the core engine; if implemented, they must be gated behind cargo feature flags and treated as best-effort experimental adapters.

---

## 5. Phase 3 Deliverable Exit Criteria Verification

| Exit Criterion | Status | Evidence |
|---|---|---|
| Candidate providers evaluated across 5 dimensions | ✅ Complete | Section 2 Feasibility Matrix |
| Discovery and playback evaluated separately | ✅ Complete | Section 3 Detailed Assessments |
| Authentication requirements documented | ✅ Complete | Sections 2 & 3 |
| Legal, ToS, and operational risks documented | ✅ Complete | Section 3 |
| Clear Go / No-Go recommendations established | ✅ Complete | Section 4 Synthesis |