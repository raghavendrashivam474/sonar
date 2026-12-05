# SONAR — S6.3.1 Audio File Discovery Specification

## 1. Responsibility
`src/library/discovery.rs` provides standalone, presentation-independent recursive filesystem discovery of supported local audio files. It does **not** decode audio or extract container tags.

## 2. Supported Format Policy
Discovery filters candidate files by case-insensitive file extension matching SONAR's verified Symphonia decoder configuration:
- `.wav` -> `SupportedAudioFormat::Wav`
- `.flac` -> `SupportedAudioFormat::Flac`
- `.mp3` -> `SupportedAudioFormat::Mp3`
- `.ogg` -> `SupportedAudioFormat::Ogg`

Files with other extensions (or no extension) are counted in `DiscoveryStats::unsupported_files_skipped` and ignored. Zero-byte files with supported extensions are reported as `DiscoveryIssueKind::EmptyFile` and excluded from `discovered_files`.

## 3. Path Normalization & Deduplication
- `normalize_path_components(path: &Path) -> String` decomposes paths using `std::path::Component`:
  - Converts Windows verbatim disk prefixes (`\\?\C:\Music\Song.mp3`) to standard normalized form (`C:/Music/Song.mp3`).
  - Converts Windows verbatim UNC prefixes (`\\?\UNC\server\share\Song.mp3`) to `//server/share/Song.mp3`.
  - Resolves `.` and lexical `..` segments cleanly and joins components using `/`.
- During traversal, `std::fs::canonicalize` is attempted first (with fallback to lexical normalization if canonicalization is unsupported by the environment), preventing duplicate entries when symlink aliases point to the same underlying file.
- Visited canonical directories are tracked in a `HashSet<String>` to prevent infinite recursion on directory symlink loops.

## 4. Error Handling & Subdirectory Fault Isolation
- **Root Validation (`DiscoveryError`):** If the user-supplied root directory does not exist, is a regular file, or cannot be opened at the root level, `discover_directory` returns `Err(DiscoveryError)`.
- **Subdirectory & Entry Fault Isolation (`DiscoveryIssue`):** Once root traversal starts, an unreadable subdirectory, broken symlink, or failed file `metadata()` call is recorded in `DiscoveryResult::issues` and increments `stats.errors_encountered`, while traversal of all remaining directories and files continues uninterrupted.

## 5. Phase 2 Closeout — Review Conditions Disposition

### 5.1 Test-Count Reconciliation (Closeout Requirement 1)

The 129-vs-135 discrepancy between the S6.3 Phase 0 baseline and the S6.2 release
verification is fully explained by **feature scope**, not by test regressions.

| Verification Run | Exact Command | Feature Scope | Total |
|---|---|---|---|
| S6.2 release (`07-post_completion_report.md`) | `cargo test --all-targets --all-features` | default + `flutter` | **135** |
| S6.3 Phase 0 baseline audit (`01-baseline-audit.md`) | `cargo test --quiet` | default (`cli`, `tui`) | **129** |
| S6.3 Phase 2 (commit `1a48129`) | `cargo test --quiet` | default (`cli`, `tui`) | **137** |
| S6.3 Phase 2 (commit `1a48129`) | `cargo test --all-features --quiet` | default + `flutter` | **143** |
| S6.3 Phase 2 (commit `1a48129`) | `cargo test --no-default-features --quiet` | library core only | **123** |

Reconciliation chain:
- 129 (default features) + 6 `flutter`-gated bridge unit tests (`src/bridge/service.rs`) = **135**, identical to the S6.2 release verification total. The two historical numbers were produced by different commands, not different outcomes.
- 135 (S6.2 all-features) + 8 Phase 2 discovery tests = **143**, identical to the current `--all-features` total.
- Default-features per-target breakdown (137): lib 112 (104 baseline + 8 Phase 2), bin `sonar` 1, `application_orchestration_tests` 5, `decoder_tests` 12, `diagnostics_tests` 3 (cli-gated), `domain_queue_integration_tests` 1, `playback_tests` 3, doctests 0.
- `--no-default-features` compiles the pure library core (103 lib tests) plus the integration suites that do not require CLI features; all CLI/TUI/Flutter-gated targets are excluded. All tests pass in every configuration.
- The Phase 2 closeout commit adds 2 real-filesystem symlink tests. Windows environments without symlink-creation privileges (Developer Mode / `SeCreateSymbolicLinkPrivilege`) exercise the documented graceful-degradation branch, so the tests remain deterministic on all supported platforms.

Conclusion: **zero regressions**; Phase 2 adds exactly its new tests on top of both historical baselines.

### 5.2 Symlink & Canonicalization Failure Behavior (Closeout Requirement 2)

Verified by direct execution (the `symlink_tests` module in `discovery.rs`) and code-path analysis:

| Scenario | Observed Behavior |
|---|---|
| Symlink to an accessible **file** | Followed via `fs::metadata`; discovered as a file; `canonicalize` resolves to the target; deduplicated against the real file within the same scan (`duplicate_files_skipped`). |
| Symlink to an accessible **directory** | Followed as a directory; canonical identity inserted into `visited_dirs`; re-encountering the same physical directory is skipped (`DirectoryCycleSkipped`). |
| Symlink to a **dangling** (missing) target | `fs::metadata` fails; recorded as a structured `EntryMetadataError` issue; scan continues; sibling files are still discovered. |
| Symlink to an **inaccessible** target | Metadata resolution fails; identical structured-issue path as a dangling link; scan continues. |
| `canonicalize()` failure on any path | `normalize_path` falls back to **lexical component normalization**; the scan never aborts on canonicalization failure. |

Known limitation (documented, accepted for S6.3): when canonicalization fails, cycle and
duplicate protection falls back to lexical path identity. Canonical and lexical
normalizations are therefore *best-effort compatible*, not guaranteed interchangeable.
Primary track identity remains canonical-path-with-lexical-fallback, as specified in
`02-library-architecture.md` §2.

### 5.3 Complete vs. Incomplete Scope Information (Closeout Requirement 3)

`DiscoveryResult` exposes sufficient information for safe scoped reconciliation:

- `status` (`CompletedCleanly` / `CompletedWithIssues`): once the root directory opens, traversal always reaches completion. A root-level failure returns `Err(DiscoveryError)` **before any library mutation occurs**, so a failed scan can never cause library entries to disappear.
- `inaccessible_directories`: normalized paths of every subdirectory whose enumeration failed. These subtrees are **unobserved** and must be excluded from any future removal scope.
- `issues`: per-entry failures (metadata errors, empty files) identifying individual unobserved paths.
- Future reconciliation policy (Phase 4/5): removal-eligible scope = successfully enumerated root scope, minus `inaccessible_directories` subtrees, minus paths appearing in `issues`. An incomplete or partially failed scan never causes unobserved tracks to disappear.

### 5.4 Location-Based Identity Statement (Closeout Requirement 4)

Reaffirmed: normalized canonical file paths are a **location-based** identity, not a
permanent identity. Moving or renaming a file, relocating a mounted volume, or changing
symlink resolution changes the identity; metadata tag edits do not. This limitation is
documented in `02-library-architecture.md` §2 and is an accepted S6.3 constraint pending
the S6.4 persistence milestone, which will deliberately revisit durable identity.
