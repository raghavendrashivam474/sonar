# S6.0.1 Persistence, Queue, and Metadata Layer Feasibility Assessment

* **Document ID:** `S6_0_1_PERSISTENCE_FEASIBILITY`
* **Sprint:** S6.0.1 (Architecture & System Discovery Baseline)
* **Author:** Engineering Team
* **Status:** APPROVED
* **Target Codebase:** `v-0.0.5` (`1e284cc6e2c94515597f477f11c7054f00017249`)
* **Date:** March 2025

---

## 1. Executive Summary

As SONAR transitions to a complete desktop and mobile audio application, it requires persistent state management for:

* **Track Library & Metadata Caching** (ID3/Vorbis tags, album art cache keys, duration, audio format).
* **Playlists & Playback Queue Management** (dynamic playlists, shuffle order, repeat mode, current index).
* **Playback State Recovery** (last played track, playback position timestamp, volume settings).
* **User Preferences & Audio Settings** (equalizer presets, visualizer smoothing factor, output device selection).

This document evaluates persistence technologies, defines a cross-platform schema, and establishes strict isolation rules ensuring database operations never interfere with real-time audio playback.

---

## 2. Technology Candidate Evaluation

| Evaluation Metric | `rusqlite` (Bundled SQLite) | `redb` (Pure Rust Key-Value) | `sled` (Pure Rust Key-Value) | JSON / Bincode Flat Files |
| :--- | :--- | :--- | :--- | :--- |
| **Architecture** | Relational SQL (Embedded C) | Pure Rust ACID Key-Value (B-Tree) | Pure Rust Embedded Key-Value | Serialized flat file dumps |
| **ACID Guarantees** | Full ACID (WAL mode) | Full ACID (Copy-On-Write) | Eventual Consistency / ACID | None (Risk of corruption) |
| **Complex Queries** | Full SQL (`JOIN`, `ORDER BY`, `LIKE`) | Manual key indexing required | Manual key indexing required | In-memory filtering only |
| **Cross-Compilation** | Requires C compiler (`bundled` feature handles Android/iOS/MSVC) | 100% Pure Rust (Trivial cross-compilation) | Pure Rust (Maintenance stagnation risks) | 100% Pure Rust |
| **Binary Size Overhead** | ~750 KB | ~300 KB | ~800 KB | < 50 KB |
| **Multi-Thread Safety** | Safe connection pooling (`r2d2`) | Multi-reader, single-writer | Lock-free lockless tree | Manual file mutex locking |
| **Mobile Portability** | Outstanding (Used across millions of iOS/Android apps) | Excellent (Pure Rust, zero NDK linking issues) | Good | Excellent |

**Recommendation:**

* **Primary Engine:** `rusqlite` with `features = ["bundled"]`. Relational capabilities are essential for library search, sorting by artist/album, playlist track ordering, and user playback history.
* **Alternative / Minimal Engine:** `redb` as a lightweight pure-Rust fallback if zero-C-toolchain constraints are mandated.

---

## 3. Relational Schema Blueprint (SQLite)

```sql
-- Track Library Cache
CREATE TABLE IF NOT EXISTS tracks (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    file_path TEXT NOT NULL UNIQUE,
    file_size_bytes INTEGER NOT NULL,
    modified_timestamp INTEGER NOT NULL,
    title TEXT,
    artist TEXT,
    album TEXT,
    album_artist TEXT,
    genre TEXT,
    track_number INTEGER,
    disc_number INTEGER,
    year INTEGER,
    duration_ms INTEGER NOT NULL,
    sample_rate INTEGER NOT NULL,
    channels INTEGER NOT NULL,
    format TEXT NOT NULL,
    bitrate_kbps INTEGER,
    added_at INTEGER NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_tracks_artist ON tracks(artist);
CREATE INDEX IF NOT EXISTS idx_tracks_album ON tracks(album);
CREATE INDEX IF NOT EXISTS idx_tracks_title ON tracks(title);

-- Playlists
CREATE TABLE IF NOT EXISTS playlists (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    name TEXT NOT NULL UNIQUE,
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL
);

-- Playlist Tracks (Many-to-Many with Order)
CREATE TABLE IF NOT EXISTS playlist_tracks (
    playlist_id INTEGER NOT NULL REFERENCES playlists(id) ON DELETE CASCADE,
    track_id INTEGER NOT NULL REFERENCES tracks(id) ON DELETE CASCADE,
    position INTEGER NOT NULL,
    PRIMARY KEY (playlist_id, position)
);

-- Active Playback Queue
CREATE TABLE IF NOT EXISTS playback_queue (
    queue_position INTEGER PRIMARY KEY,
    track_id INTEGER NOT NULL REFERENCES tracks(id) ON DELETE CASCADE,
    is_current INTEGER NOT NULL DEFAULT 0
);

-- Playback State Resume Cache
CREATE TABLE IF NOT EXISTS playback_state (
    id INTEGER PRIMARY KEY CHECK (id = 1), -- Single-row singleton table
    last_track_id INTEGER REFERENCES tracks(id),
    last_position_ms INTEGER NOT NULL DEFAULT 0,
    volume REAL NOT NULL DEFAULT 1.0,
    is_muted INTEGER NOT NULL DEFAULT 0,
    repeat_mode TEXT NOT NULL DEFAULT 'off', -- 'off', 'all', 'one'
    shuffle_enabled INTEGER NOT NULL DEFAULT 0,
    updated_at INTEGER NOT NULL
);

```

---

## 4. Concurrency & Isolation Architecture

```text
┌────────────────────────────────────────────────────────┐
│                   DART / FLUTTER UI                    │
└───────────────────────────┬────────────────────────────┘
                            │ (FRB Async Query / Mutation)
                            ▼
┌────────────────────────────────────────────────────────┐
│              RUST STORAGE / PERSISTENCE WORKER         │
│                                                        │
│  - Executes SQLite transactions in background pool     │
│  - Non-blocking async completion                       │
│  - Emits updated Playlist/Queue snapshots              │
└───────────────────────────┬────────────────────────────┘
                            │ Dispatches Next Track Path
                            ▼
┌────────────────────────────────────────────────────────┐
│              RUST PLAYBACK CONTROLLER                  │
└───────────────────────────┬────────────────────────────┘
                            │ Pre-allocates & Streams
                            ▼
┌────────────────────────────────────────────────────────┐
│             REAL-TIME AUDIO & DECODER ENGINE           │
│                                                        │
│  [Decoder Worker] ──► [SPSC Ring Buffer] ──► [Audio Callback]
│                                                        │
│  ★ ZERO SQLITE INTERACTION                             │
│  ★ ZERO DISK MUTEX CONTENTION                          │
└────────────────────────────────────────────────────────┘

```

**Strict Isolation Rules:**

* **Audio Callback Isolation:** The CPAL audio callback thread NEVER touches database connections, SQLite statements, or locks shared with the persistence layer.
* **Decoder Isolation:** The decoder thread receives resolved, validated file paths or file descriptors from the playback controller; it never queries the database directly.
* **Transaction Batching:** When scanning local storage directories (e.g., adding 5,000 library tracks), database inserts are batched inside a single SQLite transaction on a dedicated background indexing thread to avoid UI or playback micro-stutter.

---

## 5. Storage Directory Resolution Across Platforms

| Platform | Recommended Base Directory Path | Storage Type |
| --- | --- | --- |
| **Windows** | `%APPDATA%\Sonar\sonar.db` | User Local AppData |
| **Android** | `Context.getDataDir().getAbsolutePath() + "/databases/sonar.db"` | App Internal Storage (Private sandbox) |
| **macOS** | `~/Library/Application Support/Sonar/sonar.db` | Sandboxed Application Support |
| **Linux** | `~/.local/share/sonar/sonar.db` (`$XDG_DATA_HOME`) | XDG Data Directory |
| **iOS** | `NSDocumentDirectory + "/sonar.db"` | Sandboxed App Documents |

Path resolution will be performed by passing the platform-resolved storage directory from Flutter into Rust during initialization (`sonar_init_engine(storage_path: String)`).

---

## 6. S6.0.2 Implementation Checklist for Persistence

* **Feature Gating:** Add `rusqlite = { version = "0.31", features = ["bundled"], optional = true }` under a `persistence` cargo feature.
* **Repository Trait:** Define `TrackRepository` and `QueueRepository` traits in Rust core to decouple the persistence implementation from the domain models.
* **Migration Runner:** Implement embedded schema versioning (`PRAGMA user_version`) to manage future schema upgrades gracefully.

```