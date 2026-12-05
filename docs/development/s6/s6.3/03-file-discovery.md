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
