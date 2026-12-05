# SONAR — S6.1 Post-Completion Report

**Sprint:** S6.1 — Domain Models & Queue Foundation  
**Engineer:** Junior Software Engineer / Rust Developer  
**Reviewer Audience:** Senior Engineer / Architecture Owner  
**Starting Baseline:** `main` @ `15c0e3c` (Release `v-0.0.6.0.3`)  
**Working Branch:** `sprint/s6.1-domain-models-queue`  
**Final HEAD:** `367d3f0`  
**Proposed Release:** `v-0.0.6.1` (pending review & approval)  
**Status:** Implemented & Verified — Awaiting Architectural Review and Merge Approval  

---

## 1. Executive Summary

S6.1 delivered a dedicated, technology-agnostic music-domain layer (`src/domain/`) containing
typed identifiers, validated core music entities, a pure playback state machine, and a
deterministic playback queue — with **zero new crate dependencies**, **zero changes to the
real-time audio path**, and **zero regressions** against the inherited S6.0.3 baseline.

Verification delta: **94 → 130 tests** (all-features), **57 → 92 tests** (headless
`--no-default-features`), all quality gates green (`fmt`, `clippy -D warnings`, tests,
release build).

The single playback authority (`PlaybackController`), the CPAL render callback invariants,
the SPSC ring buffer, the decoder subsystem, CLI/TUI behavior, and the FRB bridge contract
were all preserved. Two small, transparently-amended commits and three engineering problems
were encountered and mitigated during execution; all are documented in Section 6.

---

## 2. Commit History (Chronological)

| # | Commit | Scope | Content |
|---|---|---|---|
| 1 | `df805ea` | `docs(s6.1)` | Initial repository state audit + pre-implementation contracts (00, 01, 05) |
| 2 | `e98ff37` | `docs(s6.1)` | Refined 01/05 contracts (two-step commit; see §6, P1) |
| 3 | `7231eac` | `feat(domain)` | Module foundation: `src/domain/mod.rs`, `errors.rs`, `pub mod domain;` in `lib.rs` |
| 4 | `6a90357` | `feat(domain)` | Strongly typed identifiers (macro-generated newtypes) + validation contract doc |
| 5 | `777f2a6` | `feat(domain)` | Core entities: `Track`, `TrackSource`, `Artist`, `Album`, `Playlist` + tests |
| 6 | `30d71e9` | `feat(domain)` | Playback domain state machine, transition rules, engine-state reconciliation |
| 7 | `77d97ad` | `feat(queue)` | Queue model, operations, navigation, 11-test contract suite |
| 8 | `e007382` | `feat(domain)` | End-to-end demonstrable integration test + `TrackDto::from_domain_track` adapter |
| 9 | `367d3f0` | `docs(s6.1)` | Test & verification report (07) + sprint closeout (08) |

Commits 5 and 8 were **amended** post-hoc to remove unused imports caught by the strict
Clippy gate. See §6 (P2/P3) and §7 (Deviations) for the full account.

---

## 3. What Was Implemented

### 3.1 WP01 — Domain Foundation & Module Boundaries

**Files:** `src/domain/mod.rs`, `src/lib.rs` (one line: `pub mod domain;`)

- The domain module is **unconditionally compiled** (not feature-gated). It is therefore
  available and fully tested in all three build configurations: headless
  (`--no-default-features`), default (CLI + TUI), and `--features flutter`.
- `src/domain/` depends on **Rust `std` only**. No `cpal`, `symphonia`, `flutter_rust_bridge`,
  `ratatui`, `crossterm`, `std::fs`, network, or database usage anywhere in the module.
  The 92 passing headless lib tests are the mechanical proof of this isolation.
- Dependency direction conforms to `DEPENDENCY-RULES.md` / `COMPONENT-BOUNDARIES.md`.
  The domain layer imports nothing above it. The only upward-facing touchpoint is the
  *adapter* in `src/bridge/dto.rs` (bridge → domain direction, which is legal).

### 3.2 WP02 — Core Music Entities

**Files:** `src/domain/track.rs`, `artist.rs`, `album.rs`, `playlist.rs`

- **`Track`**: `TrackId`, validated non-empty `title`, `Vec<ArtistId>` (multi-artist),
  `Option<AlbumId>`, `Option<Duration>`, `track_number`/`disc_number`, and `TrackSource`.
- **`TrackSource`**: two variants — `LocalFile { path }` and `Provider { provider_id, uri }`.
  Provider is a *representation* only; no provider integration exists (correctly out of scope).
- **`Artist`**: `ArtistId` + validated `name` + optional `biography`. Identity is decoupled
  from display name — two artists may share a name without colliding identity.
- **`Album`**: `AlbumId`, validated `title`, deduplicated `Vec<ArtistId>`, optional
  `release_year`, optional `artwork_uri`.
- **`Playlist`**: `PlaylistId`, validated `name`, private ordered `Vec<TrackId>` with
  `push / insert / remove_at / move_track / clear` operations. Duplicate track entries are
  permitted (documented product decision). Ordering is deterministic.
- **Adapter**: `Track::from_metadata(&AudioFileMetadata)` constructs a domain `Track` from
  the decoder's probe output (file path as canonical local identity, tag fallbacks for
  title, tag-derived artist/album IDs, duration conversion). This reuses the existing
  metadata representation instead of duplicating it.

All constructors are fallible (`Result<_, ValidationError>`); all optional metadata is
modeled as `Option`. Invalid construction never yields a half-valid entity.

### 3.3 WP03 — Identifiers, Validation & Typed Errors

**Files:** `src/domain/identifiers.rs`, `src/domain/errors.rs`

- Five strongly typed string newtypes generated via a single `macro_rules!`
  (`define_identifier!`), eliminating five copies of boilerplate: `TrackId`, `ArtistId`,
  `AlbumId`, `PlaylistId`, `QueueEntryId`. Each derives `Debug, Clone, PartialEq, Eq,
  PartialOrd, Ord, Hash`, implements `Deref<Target = str>`, `AsRef<str>`, `Display`,
  and `TryFrom<&str>` / `TryFrom<String>`.
- Construction validates non-empty / non-whitespace-only and returns typed
  `ValidationError::EmptyField` / `WhitespaceOnly` variants.
- `QueueEntryId::sequential(u64)` produces deterministic `"qentry-N"` identifiers from the
  queue's internal monotonic counter (`saturating_add` — cannot panic on overflow).
- **Typed error hierarchy**: `ValidationError`, `QueueError` (`EmptyQueue`, `EntryNotFound`,
  `InvalidPosition`, `NoCurrentEntry`, `InvalidOperation`), `PlaybackDomainError`
  (`InvalidTransition`, `NoTrackSelected`, `EmptyQueue`, `InvalidOperation`), and the
  umbrella `DomainError` with `From` conversions from all three. All follow the existing
  project convention (pure `std` enums, manual `Display`, `impl std::error::Error`) —
  matching `DecoderError`'s established pattern. No `anyhow`/`thiserror` introduced.

### 3.4 WP04 — Playback Domain Model

**Files:** `src/domain/playback.rs`

- **`PlaybackDomainState`** (pure domain): `Empty | Ready | Playing | Paused | Stopped`.
- **`PlaybackTransitionEvent`**: `TrackSelected(TrackId) | TrackUnloaded | Play | Pause |
  Stop | TrackFinished`.
- **`PlaybackContext`** couples state + active track identity and *enforces the invariant*
  that `Empty` ⇒ `current_track == None` and all active states ⇒ `current_track == Some`.
  `handle_event()` is the single transition entry point and rejects illegal transitions
  with typed `PlaybackDomainError::InvalidTransition` while leaving state unchanged.
- **Engine reconciliation** (the key design problem — see §6, P5):
  `From<PlaybackDomainState> for crate::playback::PlaybackState` and
  `TryFrom<&PlaybackState> for PlaybackDomainState` with the documented mapping:
  `Loading → Ready`, `Completed → Stopped`, `Error(msg) → Err(...)` (engine errors carry
  diagnostics and cannot be represented as pure domain state).
- **No second playback controller was introduced.** `PlaybackController` remains the sole
  authority for hardware/stream lifecycle; the domain model only validates *logical*
  transitions. Existing engine tests pass untouched.

### 3.5 WP05 — Queue Foundation (Central Deliverable)

**Files:** `src/domain/queue/{mod,model,operations,tests}.rs`

- **`QueueEntry`**: `{ id: QueueEntryId, track_id: TrackId }` — the same `TrackId` may
  appear multiple times; each occurrence has a distinct `QueueEntryId`.
- **`Queue`**: ordered `Vec<QueueEntry>`, `current_entry_id: Option<QueueEntryId>`, and a
  monotonic ID counter. The current entry is tracked **by identity, not by index** —
  this single decision makes removal-before-current, reordering, and move-across-current
  safe by construction.
- **Operations** (all semantics fixed in `05-QUEUE-DOMAIN-CONTRACT.md` *before*
  implementation, per Brief §14 Step 6):
  - *Insertion*: `push`, `extend` (bulk), `insert(index)` — returns the new entry ID;
    out-of-bounds ⇒ typed `InvalidPosition`, state unchanged.
  - *Removal*: `remove_by_id`, `remove_at`, `clear`. Removing the current entry:
    advance to the entry now occupying the same index (the "next" entry); if the removed
    entry was last, retreat to the new last entry; if the queue empties, current → `None`.
    Removing an entry *before* current preserves the current `QueueEntryId` while its
    positional index shifts down.
  - *Reordering*: `move_entry(from, to)` — removes and reinserts; entry IDs and unaffected
    relative order preserved; current pointer follows identity automatically.
  - *Navigation*: `select_first`, `set_current_entry(id)`, `set_current_index(i)`,
    `advance_next`, `retreat_previous`, `can_advance`, `can_retreat`. **No wrap-around**
    in either direction. Navigation without a selected current entry returns `None`
    (no implicit mutation).
  - *Inspection*: `len`, `is_empty`, `entries()`, `current_entry()`, `current_index()`,
    `next_entry()`, `previous_entry()`, `get(id)`.
- **Strong exception safety**: every failing operation returns a typed `QueueError` and
  leaves the queue byte-identical. This is directly asserted in tests.
- **11 unit tests** in `queue/tests.rs` cover every contracted edge case, plus the
  full end-to-end scenario in the integration test (below).

### 3.6 WP06 — Integration, Compatibility & Regression

**Files:** `tests/domain_queue_integration_tests.rs`, `src/bridge/dto.rs` (additive)

- One integration test encodes **every item of Brief §11.1 (Demonstrable End Product)**:
  entity construction with associations, playlist ordering, queue population with a
  duplicate, insertion at a position, reordering, selection, next/prev navigation to
  boundaries, removal of the current entry (advance/retreat cases), clear, typed-error
  safety on invalid operations, and the playback state lifecycle — all without any audio
  device, decoder, database, or filesystem dependency.
- **Bridge adapter**: `TrackDto::from_domain_track(&Track, Option<&str>, Option<&str>)`
  added to `src/bridge/dto.rs`. Purely additive — no existing DTO, signature, `#[frb]`
  function, or test was modified, therefore **no FRB code regeneration was required**
  and the Flutter side is untouched.
- No changes to `src/audio/`, `src/output/`, `src/pipeline/`, `src/playback/` internals,
  `src/cli/`, `src/tui/`, or `Cargo.toml`.

---

## 4. How It Was Implemented (Approach)

1. **Audit-first, per Brief §14.** No structs were written before the repository audit
   (`00-REPOSITORY-STATE-AUDIT.md`) and the two *pre-implementation* contracts
   (`01-DOMAIN-ARCHITECTURE.md`, `05-QUEUE-DOMAIN-CONTRACT.md`). This surfaced the fact
   that `AudioFileMetadata`, `PlaybackState`, `TrackDto`, and `BridgeService` already
   exist — which changed the plan from "create models" to "create the *missing domain
   layer* and bridge to what exists via adapters."
2. **Zero new dependencies.** The identifier strategy (string newtypes + sequential
   generation) deliberately avoids UUID crates. The error strategy deliberately avoids
   error-macro crates. `Cargo.toml` is byte-identical to the baseline.
3. **Macro-generated identifiers** to keep five newtypes consistent and DRY while staying
   on `macro_rules!` (no `proc-macro` dependency).
4. **Identity-tracked queue pointer** (`Option<QueueEntryId>`, never a raw index) — the
   single structural decision that makes all ten contracted edge cases fall out naturally
   instead of requiring index-reconciliation logic scattered across operations.
5. **Adapter pattern at both boundaries**: engine → domain (`Track::from_metadata`,
   `TryFrom<&PlaybackState>`) and domain → bridge (`TrackDto::from_domain_track`).
   Neither boundary's existing types or tests were modified.
6. **Gate discipline**: `cargo fmt` → `clippy -D warnings` → headless tests → all-features
   tests executed before every commit; final release build executed at closeout.
7. **Documentation written with the code, not after it**: `02/03/04/06` were authored in
   the same block as their respective work packages.

---

## 5. Problems Faced & Mitigations

### P1 — PowerShell multi-line paste corruption (tooling)
- **Symptom:** Parser errors (`Unexpected token 'Create'`), an invalid variable reference
  (`"...in $docDir:"` — PowerShell parses `$docDir:` as a scope/drive qualifier), and a
  stuck `>>` continuation prompt that left the console unusable until `Ctrl+C`.
- **Root cause:** Large here-string pastes through the console; the `'@` terminator must
  sit alone on its own line, and long pastes lost that guarantee. Additionally, a
  variable followed by `:` inside a double-quoted string is invalid PowerShell syntax.
- **Mitigation:** Standardized on the pattern `$content = @' ... '@` followed by
  `[System.IO.File]::WriteAllText($path, $content)` on its own line, single-line git
  commands, and — for edits — **surgical `.Replace()` string operations** on file content
  rather than full rewrites. No repository state was ever corrupted by these failures
  (unparsed input executes nothing); recovery was verified with `git status` each time.
- **Process improvement for S6.2:** deliver scripts as `.ps1` files (paste into editor,
  execute with `powershell -File`), or gate native commands on `$LASTEXITCODE`.

### P2 — Strict Clippy failure committed (playlist.rs, unused `DomainError` import)
- **Symptom:** `cargo clippy --all-targets --all-features -- -D warnings` failed with
  `unused import: DomainError`, yet the script continued and committed anyway.
- **Root cause:** In Windows PowerShell 5.1, `$ErrorActionPreference = "Stop"` does **not**
  trap non-zero exit codes of *native* commands (cargo). The gate ran, printed the error,
  and execution fell through to `git commit`.
- **Mitigation:** Surgical `.Replace()` removal of the unused import, re-ran the full gate
  (clean), then `git commit --amend`. The bad commit never reached `main` and the final
  history contains only the corrected version.
- **Systemic fix adopted:** every subsequent block re-verified all gates before amending,
  and the failure class was watched for explicitly (see P3).

### P3 — Same failure class recurred (integration test, unused `DomainError` import)
- **Symptom/Root cause:** Identical to P2, in the newly authored
  `tests/domain_queue_integration_tests.rs` (imported the full domain prelude; one item
  unused).
- **Mitigation:** Same surgical fix + gate re-run + amend (`e007382`). The strict gate
  caught both instances before merge — which is exactly what `-D warnings` exists for.
  Authoring habit corrected: import only what is used.

### P4 — Engine vs. domain state-model mismatch (design)
- **Problem:** The engine's `PlaybackState` has 8 states including `Loading`, `Completed`,
  and `Error(String)` — hardware/worker lifecycle concerns a pure domain model must not
  absorb, yet a domain model that cannot be reconciled with the engine would be useless.
- **Resolution:** A 5-state pure model with a documented, deterministic mapping
  (`Loading → Ready`, `Completed → Stopped`) and an *explicit refusal* to map `Error`
  (`TryFrom` returns `PlaybackDomainError`). Rationale: engine errors carry diagnostic
  payloads; pretending they are a pure domain state would smuggle infrastructure detail
  into the domain. Recorded in `04-PLAYBACK-DOMAIN.md`.
- **Residual semantic note for review:** the domain allows `Stopped → Playing` (replay)
  because the engine's `play()` re-loads from the stored path in that case; the domain
  model does not model the *reload* — that will be the application layer's job in S6.2.

### P5 — Queue edge-case ambiguity (design)
- **Problem:** The brief identified ten under-specified behaviors (current-entry removal,
  removal-before-current, move-across-current, wrap-around, navigation with no selection,
  …). Choosing these *during* implementation is how queues become non-deterministic.
- **Resolution:** All ten decisions were fixed in `05-QUEUE-DOMAIN-CONTRACT.md` **before**
  any queue code existed (Brief §14 Step 6), then implemented and asserted test-by-test.
  Strong exception safety (failing ops leave state untouched) was adopted as a blanket
  guarantee.

### P6 — Identity strategy without new dependencies (design)
- **Problem:** Identifiers needed to be validated, hashable, orderable, and typed —
  without adding a UUID crate and without database-generated assumptions.
- **Resolution:** String newtypes via macro; per-queue sequential `QueueEntryId`
  (`saturating_add` overflow safety). Local track identity = canonical file path,
  deliberately consistent with how the existing `TrackDto::from_metadata` already derives
  `id`/`uri` — one identity convention across the codebase, not two.

### P7 — Environmental noise (non-blocking)
- **LF→CRLF git warnings** on Windows (`core.autocrlf`): cosmetic, consistent with
  pre-existing repo behavior, no action taken.
- **PDB output filename collision warning** (lib + bin both named `sonar`): pre-existing
  since before S6.1, *not introduced by this sprint*, flagged for a future housekeeping
  decision (e.g., bin rename or separate compile). Out of S6.1 scope.

---

## 6. Verification Evidence

| Gate | Baseline (v-0.0.6.0.3) | Final (367d3f0) | Status |
|---|---|---|---|
| `cargo fmt --all -- --check` | 0 diffs | 0 diffs | **PASS** |
| `cargo clippy --all-targets --all-features -- -D warnings` | 0 warnings | 0 warnings | **PASS** |
| `cargo test --lib --no-default-features` | 57 passed | **92 passed** (+35) | **PASS** |
| `cargo test --all-targets --all-features` | 94 passed | **130 passed** (+36) | **PASS** |
| `cargo build --release --all-targets --all-features` | success | success | **PASS** |

Final all-features breakdown: 110 lib + 1 bin + 12 decoder + 3 diagnostics + 1 domain-queue
integration + 3 playback. All existing suites pass unmodified — no test was deleted,
weakened, or ignored.

New test inventory (36): identifiers 5, errors 5, artist 3, album 3, track 3, playlist 2,
playback 3, queue 11, integration 1.

Headless proof of domain isolation: all 35 new unit tests execute under
`--no-default-features` — no audio device, no TUI, no FRB.

---

## 7. Deviations from the Brief

1. **Two amended commits** (`777f2a6`, `e007382`) — caused by P2/P3. Disclosed rather than
   hidden; the amended history is the only history on the branch. No force-push to shared
   branches occurred; `main` is untouched.
2. **Two `docs(s6.1)` commits at start** instead of one — fallout of P1, re-executed as a
   follow-up commit rather than interactive rebase, keeping history append-only.
3. **Docs 02/03/04 authored alongside code** instead of up front. The brief mandates
   pre-implementation contracts only for the audit, domain boundary, and queue semantics
   (Steps 3–6), which were honored; entity/identifier/playback specs were finalized with
   their implementations to match audited reality.
4. **No ADRs filed** — correct outcome, not an omission: no architectural contract was
   changed. `COMPONENT-BOUNDARIES.md` §2.1 already specified the domain layer's concepts
   (`TrackId`, `PlaybackQueue`, `PlaylistItem`, `PlaybackState`); S6.1 *implements* the
   specified layer rather than altering it.

---

## 8. Status Classification (Brief §13 Requirement)

**Implemented and verified:**
- Domain module, identifiers, validation, typed errors, all five entities, playback domain
  state machine + engine mapping, full queue operation set with contracted semantics,
  end-to-end demonstrable integration test, bridge domain adapter, all nine documents.

**Documented but not implemented (by design, out of scope):**
- Repeat/shuffle modes, queue-advance-on-track-completion orchestration, provider-backed
  sources (representation only), persistence.

**Deferred (recommended S6.2+):**
- Queue ↔ `PlaybackController` orchestration through the application layer (the queue
  intentionally does not drive audio), queue exposure through the FRB bridge, playlist
  persistence, library indexing, artist identity resolution/normalization.

**Blocked:** none.

---

## 9. Known Limitations & Review Focus Points

1. `QueueEntryId` uniqueness is **per-queue** (each `Queue` has its own counter). Two
   queues can produce identical `"qentry-N"` strings. Correct for current usage; must be
   revisited if entries ever cross queue boundaries.
2. `ArtistId`/`AlbumId` derived from tag strings in `Track::from_metadata` is a
   **simplification** — "Daft Punk" the tag and the canonical artist entity are conflated
   at the adapter boundary. Acceptable for local-file playback; real identity resolution
   is a library-layer concern.
3. `new_unchecked()` on identifiers is a public `const fn` shifting the validation
   invariant to the caller. Currently unused by production code (available for
   performance-sensitive internal paths); flag for review — it could be made
   `pub(crate)` or removed.
4. Domain `Stopped → Playing` does not model the engine's reload behavior (§5, P4
   residual note) — application-layer responsibility in S6.2.
5. `TrackDto::from_domain_track` requires caller-supplied artist/album display names
   because the domain `Track` stores IDs, not names. Intentional (name resolution is a
   library concern); the signature will feel the effect until a library/index layer exists.

---

## 10. Recommended Next Milestone

**S6.2 — Application Playback Orchestration & Queue Integration**
- Introduce the application-layer coordinator that owns the domain `Queue` and drives the
  *existing* `PlaybackController` (single authority preserved) via `PlaybackCommand`.
- Wire track-completion (`PlaybackState::Completed`) to queue `advance_next()` and
  `PlaybackContext::TrackFinished`.
- Expose minimal queue operations through `BridgeService` (with DTOs, per BRIDGE-CONTRACT)
  and CLI/TUI.
- This is the first sprint where domain, engine, and presentation meet — and it is
  precisely why S6.1 was kept strictly pure.

---

## 11. Sign-Off

| Item | Status |
|---|---|
| All quality gates green | ✅ |
| No regressions vs. baseline | ✅ |
| Protected subsystems untouched | ✅ (only additive change: `bridge/dto.rs` adapter) |
| Real-time callback invariants preserved | ✅ |
| No unapproved architecture changes | ✅ (no ADRs required) |
| Working tree clean, ready for review | ✅ |
| Merge into `main` + tag `v-0.0.6.1` | ⏳ Awaiting senior review & release approval |