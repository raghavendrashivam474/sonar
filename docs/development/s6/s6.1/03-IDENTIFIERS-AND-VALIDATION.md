# SONAR — S6.1 Identifiers & Validation Specification

**Sprint:** S6.1 — Domain Models & Queue Foundation  
**Module:** `src/domain/identifiers`  

---

## 1. Domain Identifiers

All domain identifiers are strongly-typed newtypes wrapping `String`:

| Identifier | Associated Entity | Validation Rules |
|---|---|---|
| `TrackId` | `Track` | Non-empty, non-whitespace-only. |
| `ArtistId` | `Artist` | Non-empty, non-whitespace-only. |
| `AlbumId` | `Album` | Non-empty, non-whitespace-only. |
| `PlaylistId` | `Playlist` | Non-empty, non-whitespace-only. |
| `QueueEntryId` | `QueueEntry` | Non-empty, non-whitespace-only. Supports deterministic monotonic generation (`QueueEntryId::sequential(u64)`). |

---

## 2. Invariants & Traits

- **Strong Type Safety**: A `TrackId` cannot be mistakenly passed to an API expecting an `ArtistId` or `QueueEntryId`.
- **Zero-Allocation String Access**: Implements `Deref<Target = str>` and `AsRef<str>`.
- **Formatting**: Implements `Display` and `Debug`.
- **Containers**: Implements `Eq`, `Hash`, `Ord`, `PartialOrd` for direct use in `HashSet`, `HashMap`, `BTreeSet`, and sort operations.
- **Fallible Construction**: `new(impl Into<String>) -> Result<Self, ValidationError>` and `TryFrom<&str>` / `TryFrom<String>`.