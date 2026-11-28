# SONAR — Local Persistence Boundary Specification

**Document Version:** 1.0.0  
**Effective Sprint:** S6.0.2  
**Status:** Approved Specification  

---

## 1. Persistence Selection: SQLite (`rusqlite` bundled)

Per the S6.0.1 persistence evaluation, SQLite via `rusqlite` (with bundled C source) is selected as the local persistence engine for SONAR:

* **ACID Compliant:** Robust metadata caching and transactional playlist management.
* **Embedded & Zero-Configuration:** Single `.db` file in the platform standard data directory (`AppData/Roaming` on Windows, `~/.local/share` on Linux, `/data/data/...` on Android).
* **FTS5 Full-Text Search:** High-performance instant search across thousands of indexed tracks, artists, and albums.

---

## 2. Strict Real-Time Isolation Boundary

* **Zero Database Access on Audio Thread:** No SQLite query, insert, or migration may ever execute on the CPAL audio callback or decoder worker thread.
* **Background Execution:** All persistence operations execute on dedicated asynchronous tasks or background worker threads.
* **Repository Pattern:** The application interacts with persistence strictly via trait abstractions (`TrackRepository`, `PlaylistRepository`), enabling mock implementations for automated testing.