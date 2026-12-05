//! # SONAR — Local Audio File Discovery (S6.3.1)
//!
//! Performs recursive, fault-tolerant directory traversal to discover candidate
//! local audio files matching SONAR's verified decoding capabilities.
//!
//! ## Architectural Safeguards
//! - Does NOT decode audio packets or allocate PCM buffers.
//! - Does NOT depend on Flutter or presentation types.
//! - Isolates subdirectory and individual entry I/O errors so that a single
//!   inaccessible folder or broken file never aborts the entire scan.

use std::collections::HashSet;
use std::fmt;
use std::fs;
use std::io;
use std::path::{Component, Path, PathBuf, Prefix};

/// Audio file formats supported by SONAR's current Symphonia decoding pipeline.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SupportedAudioFormat {
    /// Waveform Audio File Format (`.wav`).
    Wav,
    /// Free Lossless Audio Codec (`.flac`).
    Flac,
    /// MPEG-1/2 Audio Layer III (`.mp3`).
    Mp3,
    /// Ogg Vorbis container (`.ogg`).
    Ogg,
}

impl SupportedAudioFormat {
    /// Identifies a [`SupportedAudioFormat`] from a file extension (case-insensitive).
    #[must_use]
    pub fn from_extension(ext: &str) -> Option<Self> {
        match ext.trim().to_ascii_lowercase().as_str() {
            "wav" => Some(Self::Wav),
            "flac" => Some(Self::Flac),
            "mp3" => Some(Self::Mp3),
            "ogg" => Some(Self::Ogg),
            _ => None,
        }
    }

    /// Identifies a [`SupportedAudioFormat`] from a [`Path`]'s extension.
    #[must_use]
    pub fn from_path(path: &Path) -> Option<Self> {
        let ext = path.extension()?.to_str()?;
        Self::from_extension(ext)
    }

    /// Canonical lowercase file extension string (without leading dot).
    #[must_use]
    pub const fn extension_str(self) -> &'static str {
        match self {
            Self::Wav => "wav",
            Self::Flac => "flac",
            Self::Mp3 => "mp3",
            Self::Ogg => "ogg",
        }
    }
}

impl fmt::Display for SupportedAudioFormat {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Wav => write!(f, "WAV"),
            Self::Flac => write!(f, "FLAC"),
            Self::Mp3 => write!(f, "MP3"),
            Self::Ogg => write!(f, "OGG"),
        }
    }
}

/// Top-level error when the root scan target itself is invalid or inaccessible.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DiscoveryError {
    /// Provided root path was empty or whitespace-only.
    EmptyPath,
    /// Root path does not exist on the filesystem.
    DirectoryNotFound(String),
    /// Root path exists but is a regular file rather than a directory.
    NotADirectory(String),
    /// Insufficient permissions to access the root directory.
    PermissionDenied(String),
    /// General I/O failure accessing the root directory.
    IoError { path: String, reason: String },
}

impl fmt::Display for DiscoveryError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyPath => write!(f, "Discovery directory path must not be empty"),
            Self::DirectoryNotFound(p) => write!(f, "Directory not found: {p}"),
            Self::NotADirectory(p) => write!(f, "Path is not a directory: {p}"),
            Self::PermissionDenied(p) => write!(f, "Permission denied accessing directory: {p}"),
            Self::IoError { path, reason } => write!(f, "I/O error accessing '{path}': {reason}"),
        }
    }
}

impl std::error::Error for DiscoveryError {}

/// Classification of non-fatal issues encountered on individual entries during a scan.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DiscoveryIssueKind {
    /// A subdirectory could not be opened or read (e.g. permission denied).
    InaccessibleDirectory,
    /// A directory entry or file metadata could not be inspected.
    EntryMetadataError,
    /// A file with a supported audio extension contained zero bytes.
    EmptyAudioFile,
    /// A directory cycle (e.g. symlink loop) was detected and skipped.
    DirectoryCycleSkipped,
}

impl fmt::Display for DiscoveryIssueKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InaccessibleDirectory => write!(f, "Inaccessible directory"),
            Self::EntryMetadataError => write!(f, "Metadata read error"),
            Self::EmptyAudioFile => write!(f, "Empty audio file (0 bytes)"),
            Self::DirectoryCycleSkipped => write!(f, "Directory symlink cycle skipped"),
        }
    }
}

/// A non-fatal issue recorded during directory traversal.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiscoveryIssue {
    /// Path where the issue occurred (normalized when available).
    pub path: String,
    /// Category of the issue.
    pub kind: DiscoveryIssueKind,
    /// Human-readable diagnostic message.
    pub detail: String,
}

/// A candidate audio file discovered on the local filesystem.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiscoveredAudioFile {
    /// Original OS path used to open the file.
    pub original_path: PathBuf,
    /// Normalized location-based path string (forward-slash separated, verbatim prefix stripped).
    pub normalized_path: String,
    /// Detected supported audio format based on extension policy.
    pub format: SupportedAudioFormat,
    /// File size in bytes (guaranteed > 0).
    pub file_size_bytes: u64,
}

/// Aggregate counters collected during a directory discovery run.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DiscoveryStats {
    /// Total directories visited (including the root directory).
    pub directories_scanned: usize,
    /// Total non-directory filesystem entries inspected.
    pub files_inspected: usize,
    /// Number of valid candidate audio files discovered.
    pub audio_files_discovered: usize,
    /// Number of files skipped because their extension is not a supported audio format.
    pub unsupported_files_skipped: usize,
    /// Number of zero-byte files with audio extensions rejected.
    pub empty_audio_files_skipped: usize,
    /// Number of duplicate file paths skipped within the same scan.
    pub duplicate_files_skipped: usize,
    /// Number of non-fatal filesystem or entry errors encountered.
    pub errors_encountered: usize,
}

/// Final completion status of a discovery scan.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiscoveryCompletionStatus {
    /// All reachable directories were scanned with zero non-fatal issues.
    CompletedCleanly,
    /// Traversal finished, but one or more non-fatal issues (e.g. inaccessible subfolder or empty file) occurred.
    CompletedWithIssues,
}

/// Complete structured output of an audio directory discovery scan.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiscoveryResult {
    /// Original root directory requested by the caller.
    pub root_path: PathBuf,
    /// Normalized path of the root directory.
    pub normalized_root: String,
    /// Deterministically ordered list of discovered candidate audio files.
    pub discovered_files: Vec<DiscoveredAudioFile>,
    /// Non-fatal issues recorded during traversal.
    pub issues: Vec<DiscoveryIssue>,
    /// Normalized paths of subdirectories that could not be entered (used for scoped reconciliation safety).
    pub inaccessible_directories: Vec<String>,
    /// Summary counters for the scan.
    pub stats: DiscoveryStats,
    /// Overall completion status.
    pub status: DiscoveryCompletionStatus,
}

/// Normalizes a filesystem path by resolving `std::fs::canonicalize` when possible
/// and formatting components into a consistent location-based string.
///
/// ## Platform Behavior
/// - Decomposes `std::path::Component` structured variants rather than fragile substring replacement.
/// - On Windows, converts verbatim disk prefixes (`\\?\C:\Music\track.flac`) to `C:/Music/track.flac`
///   and verbatim UNC prefixes (`\\?\UNC\server\share\track.flac`) to `//server/share/track.flac`.
/// - Joins normal path segments with `/` for cross-layer consistency while preserving original filename case.
#[must_use]
pub fn normalize_path(path: &Path) -> String {
    match fs::canonicalize(path) {
        Ok(canonical) => normalize_lexical_path(&canonical),
        Err(_) => normalize_lexical_path(path),
    }
}

/// Performs structured component-by-component lexical normalization of a [`Path`]
/// without touching the filesystem.
#[must_use]
pub fn normalize_lexical_path(path: &Path) -> String {
    let raw = path.to_string_lossy();
    // Handle Windows-style paths even when tested on non-Windows hosts or verbatim strings
    if let Some(win_normalized) = try_normalize_windows_verbatim_or_drive(&raw) {
        return win_normalized;
    }

    let mut prefix_part = String::new();
    let mut has_root = false;
    let mut segments: Vec<String> = Vec::new();

    for comp in path.components() {
        match comp {
            Component::Prefix(prefix_comp) => {
                prefix_part = format_prefix(&prefix_comp);
            }
            Component::RootDir => {
                has_root = true;
            }
            Component::CurDir => {}
            Component::ParentDir => {
                if !segments.is_empty() {
                    segments.pop();
                }
            }
            Component::Normal(os_str) => {
                segments.push(os_str.to_string_lossy().into_owned());
            }
        }
    }

    let joined = segments.join("/");
    if !prefix_part.is_empty() {
        if prefix_part.starts_with("//") {
            if joined.is_empty() {
                prefix_part
            } else {
                format!("{prefix_part}/{joined}")
            }
        } else if has_root {
            if joined.is_empty() {
                format!("{prefix_part}/")
            } else {
                format!("{prefix_part}/{joined}")
            }
        } else if joined.is_empty() {
            prefix_part
        } else {
            format!("{prefix_part}/{joined}")
        }
    } else if has_root {
        if joined.is_empty() {
            "/".to_string()
        } else {
            format!("/{joined}")
        }
    } else {
        joined
    }
}

fn format_prefix(prefix_comp: &std::path::PrefixComponent<'_>) -> String {
    match prefix_comp.kind() {
        Prefix::VerbatimDisk(drive) | Prefix::Disk(drive) => {
            let letter = (drive as char).to_ascii_uppercase();
            format!("{letter}:")
        }
        Prefix::VerbatimUNC(server, share) | Prefix::UNC(server, share) => {
            format!("//{}/{}", server.to_string_lossy(), share.to_string_lossy())
        }
        Prefix::Verbatim(v) | Prefix::DeviceNS(v) => v.to_string_lossy().into_owned(),
    }
}

/// Structured lexical normalizer for explicit Windows verbatim (`\\?\`) and drive-letter
/// paths so unit tests behave identically on both Windows and POSIX targets.
fn try_normalize_windows_verbatim_or_drive(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if let Some(rest) = trimmed.strip_prefix(r"\\?\UNC\") {
        return Some(normalize_slash_segments("//", rest));
    }
    if let Some(rest) = trimmed.strip_prefix(r"\\?\") {
        if is_ascii_drive_prefix(rest) {
            let drive = rest.chars().next()?.to_ascii_uppercase();
            let tail = &rest[2..];
            return Some(normalize_slash_segments(&format!("{drive}:/"), tail));
        }
    }
    if is_ascii_drive_prefix(trimmed) && trimmed.contains('\\') {
        let drive = trimmed.chars().next()?.to_ascii_uppercase();
        let tail = &trimmed[2..];
        return Some(normalize_slash_segments(&format!("{drive}:/"), tail));
    }
    None
}

fn is_ascii_drive_prefix(s: &str) -> bool {
    let bytes = s.as_bytes();
    bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':'
}

fn normalize_slash_segments(root_prefix: &str, tail: &str) -> String {
    let mut stack: Vec<&str> = Vec::new();
    for part in tail.split(['\\', '/']) {
        match part {
            "" | "." => {}
            ".." => {
                stack.pop();
            }
            normal => stack.push(normal),
        }
    }
    let joined = stack.join("/");
    if joined.is_empty() {
        root_prefix.to_string()
    } else if root_prefix.ends_with('/') {
        format!("{root_prefix}{joined}")
    } else {
        format!("{root_prefix}/{joined}")
    }
}

/// Abstraction over filesystem directory reading to enable deterministic testing
/// of partial subdirectory failures (e.g. permission denied on one child folder).
pub(crate) trait DirectoryOps {
    fn read_dir_entries(&self, dir: &Path) -> io::Result<Vec<io::Result<PathBuf>>>;
    fn entry_metadata(&self, path: &Path) -> io::Result<EntryMeta>;
    fn canonical_or_normalized(&self, path: &Path) -> String;
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct EntryMeta {
    pub is_dir: bool,
    pub is_file: bool,
    pub len: u64,
}

struct StdDirectoryOps;

impl DirectoryOps for StdDirectoryOps {
    fn read_dir_entries(&self, dir: &Path) -> io::Result<Vec<io::Result<PathBuf>>> {
        let rd = fs::read_dir(dir)?;
        Ok(rd.map(|res| res.map(|e| e.path())).collect())
    }

    fn entry_metadata(&self, path: &Path) -> io::Result<EntryMeta> {
        let m = fs::metadata(path)?;
        Ok(EntryMeta {
            is_dir: m.is_dir(),
            is_file: m.is_file(),
            len: m.len(),
        })
    }

    fn canonical_or_normalized(&self, path: &Path) -> String {
        normalize_path(path)
    }
}

/// Scans `root_dir` recursively for supported audio files.
///
/// # Errors
/// Returns [`DiscoveryError`] if `root_dir` is empty, does not exist, is not a directory,
/// or cannot be opened at the root level. Non-fatal errors in child entries or
/// subdirectories are recorded in [`DiscoveryResult::issues`] without aborting the scan.
pub fn discover_audio_files<P: AsRef<Path>>(
    root_dir: P,
) -> Result<DiscoveryResult, DiscoveryError> {
    discover_with_ops(root_dir.as_ref(), &StdDirectoryOps)
}

pub(crate) fn discover_with_ops(
    root: &Path,
    ops: &dyn DirectoryOps,
) -> Result<DiscoveryResult, DiscoveryError> {
    let display_root = root.to_string_lossy().into_owned();
    if display_root.trim().is_empty() {
        return Err(DiscoveryError::EmptyPath);
    }

    // Validate root directory accessibility
    let root_meta = ops
        .entry_metadata(root)
        .map_err(|e| map_root_io_error(&e, &display_root))?;
    if !root_meta.is_dir {
        return Err(DiscoveryError::NotADirectory(display_root));
    }

    // Verify we can actually read the root directory entries before starting
    let root_entries = ops
        .read_dir_entries(root)
        .map_err(|e| map_root_io_error(&e, &display_root))?;

    let normalized_root = ops.canonical_or_normalized(root);

    let mut stats = DiscoveryStats {
        directories_scanned: 1,
        ..DiscoveryStats::default()
    };
    let mut discovered_files: Vec<DiscoveredAudioFile> = Vec::new();
    let mut issues: Vec<DiscoveryIssue> = Vec::new();
    let mut inaccessible_directories: Vec<String> = Vec::new();
    let mut visited_dirs: HashSet<String> = HashSet::new();
    let mut seen_files: HashSet<String> = HashSet::new();

    visited_dirs.insert(normalized_root.clone());

    // Use an explicit stack with sorted child paths for deterministic, bounded recursion
    let mut dir_stack: Vec<(PathBuf, Vec<io::Result<PathBuf>>)> =
        vec![(root.to_path_buf(), root_entries)];

    while let Some((_current_dir, entries)) = dir_stack.pop() {
        let mut valid_paths: Vec<PathBuf> = Vec::with_capacity(entries.len());
        for entry_res in entries {
            match entry_res {
                Ok(p) => valid_paths.push(p),
                Err(e) => {
                    stats.errors_encountered += 1;
                    issues.push(DiscoveryIssue {
                        path: ops.canonical_or_normalized(&_current_dir),
                        kind: DiscoveryIssueKind::EntryMetadataError,
                        detail: format!("Failed to read directory entry: {e}"),
                    });
                }
            }
        }

        // Sort deterministically so traversal order does not depend on OS filesystem iteration order
        valid_paths.sort();

        let mut subdirs_to_visit: Vec<PathBuf> = Vec::new();

        for path in valid_paths {
            let meta = match ops.entry_metadata(&path) {
                Ok(m) => m,
                Err(e) => {
                    let norm = ops.canonical_or_normalized(&path);
                    stats.errors_encountered += 1;
                    issues.push(DiscoveryIssue {
                        path: norm,
                        kind: DiscoveryIssueKind::EntryMetadataError,
                        detail: format!("Failed to inspect metadata: {e}"),
                    });
                    continue;
                }
            };

            if meta.is_dir {
                let norm_dir = ops.canonical_or_normalized(&path);
                if !visited_dirs.insert(norm_dir.clone()) {
                    issues.push(DiscoveryIssue {
                        path: norm_dir,
                        kind: DiscoveryIssueKind::DirectoryCycleSkipped,
                        detail: "Directory already visited during current scan".to_string(),
                    });
                    continue;
                }
                subdirs_to_visit.push(path);
            } else if meta.is_file {
                stats.files_inspected += 1;
                match SupportedAudioFormat::from_path(&path) {
                    Some(format) => {
                        let norm_file = ops.canonical_or_normalized(&path);
                        if meta.len == 0 {
                            stats.empty_audio_files_skipped += 1;
                            stats.errors_encountered += 1;
                            issues.push(DiscoveryIssue {
                                path: norm_file,
                                kind: DiscoveryIssueKind::EmptyAudioFile,
                                detail: "Audio file has 0 bytes".to_string(),
                            });
                            continue;
                        }
                        if !seen_files.insert(norm_file.clone()) {
                            stats.duplicate_files_skipped += 1;
                            continue;
                        }
                        stats.audio_files_discovered += 1;
                        discovered_files.push(DiscoveredAudioFile {
                            original_path: path,
                            normalized_path: norm_file,
                            format,
                            file_size_bytes: meta.len,
                        });
                    }
                    None => {
                        stats.unsupported_files_skipped += 1;
                    }
                }
            }
        }

        // Push subdirectories in reverse order so they pop in ascending sorted order
        for subdir in subdirs_to_visit.into_iter().rev() {
            match ops.read_dir_entries(&subdir) {
                Ok(child_entries) => {
                    stats.directories_scanned += 1;
                    dir_stack.push((subdir, child_entries));
                }
                Err(e) => {
                    let norm_sub = ops.canonical_or_normalized(&subdir);
                    stats.errors_encountered += 1;
                    inaccessible_directories.push(norm_sub.clone());
                    issues.push(DiscoveryIssue {
                        path: norm_sub,
                        kind: DiscoveryIssueKind::InaccessibleDirectory,
                        detail: format!("Cannot read subdirectory: {e}"),
                    });
                }
            }
        }
    }

    // Sort discovered files deterministically by normalized path
    discovered_files.sort_by(|a, b| a.normalized_path.cmp(&b.normalized_path));

    let status = if issues.is_empty() {
        DiscoveryCompletionStatus::CompletedCleanly
    } else {
        DiscoveryCompletionStatus::CompletedWithIssues
    };

    Ok(DiscoveryResult {
        root_path: root.to_path_buf(),
        normalized_root,
        discovered_files,
        issues,
        inaccessible_directories,
        stats,
        status,
    })
}

fn map_root_io_error(err: &io::Error, path: &str) -> DiscoveryError {
    match err.kind() {
        io::ErrorKind::NotFound => DiscoveryError::DirectoryNotFound(path.to_string()),
        io::ErrorKind::PermissionDenied => DiscoveryError::PermissionDenied(path.to_string()),
        _ => DiscoveryError::IoError {
            path: path.to_string(),
            reason: err.to_string(),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn create_temp_test_dir(label: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("sonar_s6_3_discovery_{label}_{nanos}"));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn test_supported_audio_format_detection() {
        assert_eq!(
            SupportedAudioFormat::from_extension("wav"),
            Some(SupportedAudioFormat::Wav)
        );
        assert_eq!(
            SupportedAudioFormat::from_extension("FLAC"),
            Some(SupportedAudioFormat::Flac)
        );
        assert_eq!(
            SupportedAudioFormat::from_extension("Mp3"),
            Some(SupportedAudioFormat::Mp3)
        );
        assert_eq!(
            SupportedAudioFormat::from_extension("OGG"),
            Some(SupportedAudioFormat::Ogg)
        );
        assert_eq!(SupportedAudioFormat::from_extension("aac"), None);
        assert_eq!(SupportedAudioFormat::from_extension("m4a"), None);
        assert_eq!(SupportedAudioFormat::from_extension("txt"), None);
        assert_eq!(SupportedAudioFormat::from_extension(""), None);
    }

    #[test]
    fn test_windows_path_normalization_verbatim_and_standard() {
        let verbatim_disk = Path::new(r"\\?\C:\Users\Listener\Music\Album\01 - Intro.flac");
        assert_eq!(
            normalize_lexical_path(verbatim_disk),
            "C:/Users/Listener/Music/Album/01 - Intro.flac"
        );

        let standard_win = Path::new(r"d:\Music\Subfolder\..\Song A.mp3");
        assert_eq!(normalize_lexical_path(standard_win), "D:/Music/Song A.mp3");

        let verbatim_unc = Path::new(r"\\?\UNC\nas-server\media\flac\track.flac");
        assert_eq!(
            normalize_lexical_path(verbatim_unc),
            "//nas-server/media/flac/track.flac"
        );
    }

    #[test]
    fn test_posix_path_normalization() {
        let posix_path = Path::new("/home/listener/music/./album/../track01.ogg");
        assert_eq!(
            normalize_lexical_path(posix_path),
            "/home/listener/music/track01.ogg"
        );

        let root_only = Path::new("/");
        assert_eq!(normalize_lexical_path(root_only), "/");
    }

    #[test]
    fn test_discover_empty_directory() {
        let root = create_temp_test_dir("empty");
        let res = discover_audio_files(&root).expect("empty dir scan should succeed");
        let _ = fs::remove_dir_all(&root);

        assert_eq!(res.status, DiscoveryCompletionStatus::CompletedCleanly);
        assert!(res.discovered_files.is_empty());
        assert!(res.issues.is_empty());
        assert_eq!(res.stats.directories_scanned, 1);
        assert_eq!(res.stats.files_inspected, 0);
        assert_eq!(res.stats.audio_files_discovered, 0);
    }

    #[test]
    fn test_discover_nested_directories_and_mixed_files() {
        let root = create_temp_test_dir("nested_mixed");
        let rock_dir = root.join("Rock").join("AlbumA");
        let electronic_dir = root.join("Electronic");
        fs::create_dir_all(&rock_dir).unwrap();
        fs::create_dir_all(&electronic_dir).unwrap();

        // Supported non-empty audio files
        fs::write(root.join("root_track.wav"), b"RIFF_DUMMY_WAV_DATA").unwrap();
        fs::write(rock_dir.join("song1.MP3"), b"ID3_DUMMY_MP3_DATA").unwrap();
        fs::write(electronic_dir.join("synth.Flac"), b"fLaC_DUMMY_FLAC_DATA").unwrap();
        fs::write(electronic_dir.join("ambient.ogg"), b"OggS_DUMMY_OGG_DATA").unwrap();

        // Unsupported files
        fs::write(root.join("cover.jpg"), b"JPEG_BYTES").unwrap();
        fs::write(rock_dir.join("notes.txt"), b"LINER_NOTES").unwrap();
        fs::write(electronic_dir.join("playlist.m3u"), b"#EXTM3U").unwrap();

        // Empty (0-byte) audio file -> should be reported as issue, not valid audio file
        fs::write(rock_dir.join("corrupt_zero.mp3"), b"").unwrap();

        let res = discover_audio_files(&root).expect("nested scan should succeed");
        let _ = fs::remove_dir_all(&root);

        assert_eq!(res.status, DiscoveryCompletionStatus::CompletedWithIssues);
        assert_eq!(res.stats.directories_scanned, 4); // root, Electronic, Rock, Rock/AlbumA
        assert_eq!(res.stats.files_inspected, 8);
        assert_eq!(res.stats.audio_files_discovered, 4);
        assert_eq!(res.stats.unsupported_files_skipped, 3);
        assert_eq!(res.stats.empty_audio_files_skipped, 1);
        assert_eq!(res.stats.errors_encountered, 1);
        assert_eq!(res.issues.len(), 1);
        assert_eq!(res.issues[0].kind, DiscoveryIssueKind::EmptyAudioFile);

        let formats: Vec<SupportedAudioFormat> =
            res.discovered_files.iter().map(|f| f.format).collect();
        assert!(formats.contains(&SupportedAudioFormat::Wav));
        assert!(formats.contains(&SupportedAudioFormat::Mp3));
        assert!(formats.contains(&SupportedAudioFormat::Flac));
        assert!(formats.contains(&SupportedAudioFormat::Ogg));
    }

    #[test]
    fn test_discover_invalid_and_nonexistent_root_paths() {
        let err_empty = discover_audio_files("   ").unwrap_err();
        assert_eq!(err_empty, DiscoveryError::EmptyPath);

        let err_missing =
            discover_audio_files("nonexistent_sonar_directory_987654321").unwrap_err();
        assert!(matches!(err_missing, DiscoveryError::DirectoryNotFound(_)));

        let root = create_temp_test_dir("file_as_root");
        let file_path = root.join("single.wav");
        fs::write(&file_path, b"RIFF_WAV").unwrap();
        let err_not_dir = discover_audio_files(&file_path).unwrap_err();
        let _ = fs::remove_dir_all(&root);
        assert!(matches!(err_not_dir, DiscoveryError::NotADirectory(_)));
    }

    #[test]
    fn test_repeated_scans_produce_identical_normalized_paths() {
        let root = create_temp_test_dir("repeated");
        fs::write(root.join("TrackA.flac"), b"fLaC_1234").unwrap();
        fs::write(root.join("TrackB.mp3"), b"ID3_1234").unwrap();

        let scan1 = discover_audio_files(&root).unwrap();
        let scan2 = discover_audio_files(&root).unwrap();
        let _ = fs::remove_dir_all(&root);

        assert_eq!(scan1.discovered_files, scan2.discovered_files);
        assert_eq!(scan1.discovered_files.len(), 2);
    }

    /// Mock filesystem verifying that an inaccessible subdirectory or duplicate file entry
    /// does not abort traversal of sibling directories.
    struct MockFs {
        dirs: HashMap<PathBuf, Result<Vec<PathBuf>, io::ErrorKind>>,
        metas: HashMap<PathBuf, Result<EntryMeta, io::ErrorKind>>,
        canonical_map: HashMap<PathBuf, String>,
    }

    impl DirectoryOps for MockFs {
        fn read_dir_entries(&self, dir: &Path) -> io::Result<Vec<io::Result<PathBuf>>> {
            match self.dirs.get(dir) {
                Some(Ok(children)) => Ok(children.iter().cloned().map(Ok).collect()),
                Some(Err(kind)) => Err(io::Error::new(*kind, "simulated directory error")),
                None => Err(io::Error::new(io::ErrorKind::NotFound, "not found")),
            }
        }

        fn entry_metadata(&self, path: &Path) -> io::Result<EntryMeta> {
            match self.metas.get(path) {
                Some(Ok(m)) => Ok(*m),
                Some(Err(kind)) => Err(io::Error::new(*kind, "simulated metadata error")),
                None => Err(io::Error::new(io::ErrorKind::NotFound, "not found")),
            }
        }

        fn canonical_or_normalized(&self, path: &Path) -> String {
            self.canonical_map
                .get(path)
                .cloned()
                .unwrap_or_else(|| normalize_lexical_path(path))
        }
    }

    #[test]
    fn test_inaccessible_subdirectory_does_not_abort_scan_and_deduplicates_paths() {
        let root = PathBuf::from("/music");
        let accessible_sub = PathBuf::from("/music/accessible");
        let locked_sub = PathBuf::from("/music/locked_private");
        let song_a = PathBuf::from("/music/accessible/song_a.flac");
        let song_a_alias = PathBuf::from("/music/accessible/song_a_symlink.flac");
        let song_b = PathBuf::from("/music/root_song.mp3");

        let mut dirs = HashMap::new();
        dirs.insert(
            root.clone(),
            Ok(vec![
                accessible_sub.clone(),
                locked_sub.clone(),
                song_b.clone(),
            ]),
        );
        dirs.insert(
            accessible_sub.clone(),
            Ok(vec![song_a.clone(), song_a_alias.clone()]),
        );
        dirs.insert(locked_sub.clone(), Err(io::ErrorKind::PermissionDenied));

        let mut metas = HashMap::new();
        metas.insert(
            root.clone(),
            Ok(EntryMeta {
                is_dir: true,
                is_file: false,
                len: 0,
            }),
        );
        metas.insert(
            accessible_sub.clone(),
            Ok(EntryMeta {
                is_dir: true,
                is_file: false,
                len: 0,
            }),
        );
        metas.insert(
            locked_sub.clone(),
            Ok(EntryMeta {
                is_dir: true,
                is_file: false,
                len: 0,
            }),
        );
        metas.insert(
            song_a.clone(),
            Ok(EntryMeta {
                is_dir: false,
                is_file: true,
                len: 4096,
            }),
        );
        metas.insert(
            song_a_alias.clone(),
            Ok(EntryMeta {
                is_dir: false,
                is_file: true,
                len: 4096,
            }),
        );
        metas.insert(
            song_b.clone(),
            Ok(EntryMeta {
                is_dir: false,
                is_file: true,
                len: 2048,
            }),
        );

        let mut canonical_map = HashMap::new();
        // Both song_a and song_a_alias resolve to the same canonical target
        canonical_map.insert(song_a.clone(), "/music/accessible/song_a.flac".to_string());
        canonical_map.insert(
            song_a_alias.clone(),
            "/music/accessible/song_a.flac".to_string(),
        );

        let mock_fs = MockFs {
            dirs,
            metas,
            canonical_map,
        };

        let result = discover_with_ops(&root, &mock_fs)
            .expect("scan should complete despite locked subdirectory");

        assert_eq!(
            result.status,
            DiscoveryCompletionStatus::CompletedWithIssues
        );
        assert_eq!(result.discovered_files.len(), 2);
        assert_eq!(
            result.discovered_files[0].normalized_path,
            "/music/accessible/song_a.flac"
        );
        assert_eq!(
            result.discovered_files[1].normalized_path,
            "/music/root_song.mp3"
        );
        assert_eq!(result.stats.duplicate_files_skipped, 1);
        assert_eq!(result.stats.errors_encountered, 1);
        assert_eq!(
            result.inaccessible_directories,
            vec!["/music/locked_private".to_string()]
        );
        assert_eq!(result.issues.len(), 1);
        assert_eq!(
            result.issues[0].kind,
            DiscoveryIssueKind::InaccessibleDirectory
        );
    }
}
#[cfg(test)]
mod symlink_tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_dir_for(label: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("sonar_s6_3_symlink_{label}_{nanos}"));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn create_file_symlink(target: &Path, link: &Path) -> bool {
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(target, link).is_ok()
        }
        #[cfg(windows)]
        {
            std::os::windows::fs::symlink_file(target, link).is_ok()
        }
    }

    #[test]
    fn test_file_symlink_resolves_to_canonical_target_and_deduplicates() {
        let root = temp_dir_for("dedup");
        let real = root.join("real_song.flac");
        fs::write(&real, b"fLaC_SYMLINK_FIXTURE").unwrap();

        let link_created = create_file_symlink(&real, &root.join("alias_song.flac"));
        let result = discover_audio_files(&root).expect("scan with symlink should succeed");
        let _ = fs::remove_dir_all(&root);

        // The real file is always discovered exactly once.
        assert_eq!(result.stats.audio_files_discovered, 1);
        assert_eq!(result.discovered_files.len(), 1);
        assert!(result.discovered_files[0]
            .normalized_path
            .ends_with("real_song.flac"));

        if link_created {
            // A symlink pointing to a file (not a directory) is followed via
            // metadata, canonicalized to its target, and deduplicated within
            // the same scan instead of producing a second library candidate.
            assert_eq!(result.stats.duplicate_files_skipped, 1);
            assert_eq!(result.status, DiscoveryCompletionStatus::CompletedCleanly);
        } else {
            // Environments without symlink-creation privileges (e.g. Windows
            // without Developer Mode) still discover the real file.
            assert_eq!(result.stats.duplicate_files_skipped, 0);
        }
    }

    #[test]
    fn test_dangling_symlink_recorded_as_issue_without_aborting_scan() {
        let root = temp_dir_for("dangling");
        fs::write(root.join("good_song.mp3"), b"ID3_SYMLINK_FIXTURE").unwrap();

        let missing_target = root.join("missing_target.flac");
        let link_created = create_file_symlink(&missing_target, &root.join("dangling.flac"));

        let result =
            discover_audio_files(&root).expect("scan with dangling symlink should succeed");
        let _ = fs::remove_dir_all(&root);

        // The valid sibling file is discovered regardless of the dangling link.
        assert_eq!(result.stats.audio_files_discovered, 1);
        assert!(result
            .discovered_files
            .iter()
            .any(|f| f.normalized_path.ends_with("good_song.mp3")));

        if link_created {
            // Metadata resolution of the dangling symlink fails and is recorded
            // as a structured, non-fatal issue; traversal is unaffected.
            assert_eq!(result.stats.errors_encountered, 1);
            assert_eq!(result.issues.len(), 1);
            assert_eq!(
                result.issues[0].kind,
                DiscoveryIssueKind::EntryMetadataError
            );
            assert_eq!(
                result.status,
                DiscoveryCompletionStatus::CompletedWithIssues
            );
        } else {
            assert_eq!(result.status, DiscoveryCompletionStatus::CompletedCleanly);
        }
    }
}
