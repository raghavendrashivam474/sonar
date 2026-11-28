# SONAR S5 — Legal, Terms of Service & Policy Assessment

**Sprint:** S5 — Provider Feasibility & Hybrid Architecture Investigation  
**Phase:** 3 — Music Provider Feasibility Investigation  
**Date:** 2026-11-28  
**Author:** Junior Developer (S5 Engineering Brief)  

---

## 1. Executive Summary

This document establishes the legal, regulatory, and policy baseline governing online music streaming integrations for the SONAR project.

A key engineering requirement of SONAR is **long-term project sustainability and legal distribution**. Engineering teams frequently conflate *technical capability* (e.g., reverse-engineering an HTTP endpoint) with *legal authorization*. This assessment provides a rigorous legal and policy analysis of each candidate music provider, identifies strictly prohibited practices, and defines safe, legally defensible architectural boundaries for SONAR's hybrid engine.

---

## 2. Regulatory & Legal Frameworks

### 2.1 DRM Circumvention & Anti-Tampering (DMCA §1201 / EU Copyright Directive Article 6)
- **Applicable Statutes:** United States Digital Millennium Copyright Act (17 U.S.C. § 1201); EU Directive 2001/29/EC (InfoSoc Directive).
- **Analysis:** Circumventing technological protection measures (TPMs) such as Google Widevine DRM, Apple FairPlay, or Spotify Spirc encrypted key exchanges to extract raw audio is unlawful. Distributing tools designed primarily to bypass DRM exposes the project and its maintainers to statutory copyright liability.
- **SONAR Policy:** **Strict prohibition of DRM circumvention.** SONAR will never integrate or distribute DRM descramblers, Widevine CDM wrappers, or encrypted stream bypasses.

### 2.2 Terms of Service Violations & Automated Extraction
- **Applicable Precedents:** CFAA (Computer Fraud and Abuse Act) and commercial breach of contract standards.
- **Analysis:** Reverse-engineering internal private APIs (e.g. YouTube Innertube) and spoofing browser headers to download streams against provider terms can result in automated IP banning, CAPTCHA blocks, cease-and-desist notices, and GitHub repository takedowns (DCMA notices).
- **SONAR Policy:** Core features must not rely on fragile scraping or ToS-violating stream extraction. Any experimental research modules must be completely optional and physically separated from core distribution packages.

---

## 3. Provider-by-Provider Policy & Terms Audit

### 3.1 YouTube (Google LLC)
- **Governing Policies:**
  - YouTube Terms of Service (§5.1, §5.2)
  - YouTube Developer API Terms of Service (§III.D, §III.E)
- **Specific Restrictions:**
  1. *Audio-Only Extraction Prohibition:* Terms strictly state: *"You must not separate, isolate, or modify the audio or video components of any YouTube audiovisual content."*
  2. *Independent Player Prohibition:* Audio content from YouTube must be played inside an authorized YouTube player (e.g. IFrame or official mobile SDK) displaying proper branding, video feed, and advertisements.
  3. *Background Playback Restrictions:* Background playback without video display is a feature reserved exclusively for YouTube Premium subscribers; third-party clients providing background playback without Premium authorization violate developer policies.
- **Legal Assessment for SONAR:** Direct extraction of YouTube audio streams into SONAR's native CPAL engine is a direct violation of YouTube Terms of Service. SONAR **cannot** use YouTube as its primary or official online streaming provider.

### 3.2 Spotify (Spotify AB)
- **Governing Policies:**
  - Spotify Developer Terms of Service (§II.1, §IV.2)
- **Specific Restrictions:**
  1. *Raw Audio Access:* Full audio tracks are encrypted. The official Web API provides 30-second preview clips only.
  2. *Prohibition of Offline Caching:* Downloading, ripping, or caching Spotify audio streams is explicitly barred.
  3. *SDK Mandate:* Full playback requires embedding the official Spotify Web Playback SDK in a browser environment, restricted to Spotify Premium account holders.
- **Legal Assessment for SONAR:** Spotify is fully compliant and legally viable as a **Search and Metadata Provider**, but **cannot** serve as a direct audio stream provider for SONAR's native engine.

### 3.3 Apple Music (Apple Inc.)
- **Governing Policies:**
  - Apple MusicKit Developer Agreement
- **Specific Restrictions:**
  1. *FairPlay DRM:* Full stream playback is strictly restricted to Apple AVPlayer frameworks or MusicKit JS within authenticated browser runtimes.
  2. *Developer Account Requirement:* API calls require signed JWT developer tokens issued through a paid Apple Developer Program account.
- **Legal Assessment for SONAR:** Viable for metadata queries if developer keys are configured, but unsupported for direct Rust PCM audio decoding.

### 3.4 Jamendo Music (Jamendo S.A.)
- **Governing Policies:**
  - Jamendo Developer Terms & Creative Commons Licensing (CC-BY, CC-BY-SA, CC0)
- **Specific Permissions:**
  1. *Direct Stream Access:* The official Jamendo REST API explicitly grants developers access to direct MP3 and OGG audio stream URLs for non-commercial and application playback.
  2. *Creative Commons Compliance:* Artists on Jamendo license their tracks under Creative Commons. Playback and metadata display in open-source applications is legally authorized provided standard attribution is displayed.
- **Legal Assessment for SONAR:** **100% Legally Compliant & Authorized.** Jamendo is the gold standard for SONAR's initial online streaming integration.

### 3.5 Internet Archive (Archive.org)
- **Governing Policies:**
  - Internet Archive Terms of Use & Open Content License
- **Specific Permissions:**
  1. *Public Domain & Live Music Archiving:* Millions of concert recordings (etree collection) and historical recordings are licensed for open streaming.
  2. *Direct Stream Access:* Provides open HTTP endpoints for FLAC, OGG, and MP3 files.
- **Legal Assessment for SONAR:** **100% Legally Compliant & Authorized.**

---

## 4. Mandatory Security & Credential Rules (Reaffirming Brief §8.4 & §12.4)

The following activities are **strictly prohibited** in the SONAR codebase, documentation, and repository history:

1. **DRM Circumvention:** No decryption of Widevine, FairPlay, or PlayReady media streams.
2. **Premium-Feature Bypass:** No spoofing of subscriber-only tokens or bypassing paywalls.
3. **Cookie / Browser Session Scraping:** No importing user cookies or session files from Google Chrome, Firefox, or Edge.
4. **Credential Leakage:** No committing API keys, client secrets, passwords, or session tokens into Git.
5. **Copyright Infringement:** No redistribution of proprietary copyrighted audio files or pirated content.

---

## 5. Legally Defensible Hybrid Architecture Blueprint

To ensure complete legal compliance and sustainable distribution, SONAR's hybrid architecture shall adopt a **Capability-Based Provider Isolation Model**:

```
+-------------------------------------------------------------------+
| SONAR Application Core |
| |
| +-----------------------------------------------------------+ |
| | MusicProvider Trait | |
| | - search(query) -> Vec<TrackMetadata> | |
| | - get_stream(track_id) -> Result<AudioStreamSource> | |
| | - capabilities() -> ProviderCapabilities | |
| +-----------------------------------------------------------+ |
| | | | |
| v v v |
| +-------------+ +-------------+ +-------------+ |
| | LocalFiles | | Jamendo | | Spotify | |
| | (Full Audio)| | (Full CC) | | (Meta Only) | |
| | Status: OK | | Status: OK | | Status: OK | |
| +-------------+ +-------------+ +-------------+ |
+-------------------------------------------------------------------+
```

- Providers declare their explicit `ProviderCapabilities` (`CanSearch`, `CanFetchMetadata`, `CanStreamAudio`, `CanManagePlaylists`).
- Metadata-only providers (e.g. Spotify) can resolve metadata without being forced to provide invalid stream URLs.
- Authorized stream providers (e.g. Local files, Jamendo, Internet Archive) supply real audio streams to SONAR's native Symphonia decoder.

---

## 6. Phase 3 Legal Assessment Exit Criteria Verification

| Exit Criterion | Status | Evidence |
|---|---|---|
| Official API terms investigated | ✅ Complete | Section 3 (YouTube, Spotify, Apple, Jamendo, Archive) |
| Audio extraction & background playback restrictions documented | ✅ Complete | Sections 2.2 & 3.1 |
| DRM & legal risks analyzed | ✅ Complete | Section 2.1 |
| Prohibited activities explicitly stated | ✅ Complete | Section 4 |
| Legally defensible architectural solution proposed | ✅ Complete | Section 5 (Capability-based design) |