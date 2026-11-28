//! # SONAR — Audio File Source Abstraction
//!
//! Handles safe file opening, empty-file detection, header sniffing, and
//! creation of Symphonia [`MediaSourceStream`] instances.

use crate::decoder::error::DecoderError;
use crate::decoder::metadata::ContainerType;
use std::fs::File;
use std::io::{ErrorKind, Read, Seek, SeekFrom};
use std::path::Path;
use symphonia::core::io::{MediaSourceStream, MediaSourceStreamOptions};
use symphonia::core::probe::Hint;

/// Opened audio source ready for container probing.
pub struct OpenedSource {
    /// Canonical or user-provided file path string.
    pub file_path: String,
    /// Symphonia media source stream wrapping the file.
    pub stream: MediaSourceStream,
    /// File extension hint for the container probe.
    pub hint: Hint,
    /// Container signature detected from the initial magic bytes, if recognized.
    pub sniffed_container: Option<ContainerType>,
}

/// Opens a local audio file, validates that it is non-empty, inspects its
/// magic bytes, and wraps it in a [`MediaSourceStream`].
///
/// # Errors
/// - [`DecoderError::FileNotFound`] if the path does not exist.
/// - [`DecoderError::PermissionDenied`] if the process lacks read permissions.
/// - [`DecoderError::EmptyFile`] if the file has zero bytes.
/// - [`DecoderError::IoError`] for any other filesystem error.
pub fn open_audio_source(path: &Path) -> Result<OpenedSource, DecoderError> {
    let display_path = path.display().to_string();

    let mut file = File::open(path).map_err(|e| match e.kind() {
        ErrorKind::NotFound => DecoderError::FileNotFound(display_path.clone()),
        ErrorKind::PermissionDenied => DecoderError::PermissionDenied(display_path.clone()),
        _ => DecoderError::IoError(format!("{display_path}: {e}")),
    })?;

    let metadata = file
        .metadata()
        .map_err(|e| DecoderError::IoError(format!("{display_path}: {e}")))?;

    if metadata.is_dir() {
        return Err(DecoderError::IoError(format!(
            "{display_path}: path is a directory, not an audio file"
        )));
    }

    if metadata.len() == 0 {
        return Err(DecoderError::EmptyFile(display_path));
    }

    // Read up to 16 initial bytes to identify container magic signatures
    let mut magic = [0u8; 16];
    let bytes_read = file
        .read(&mut magic)
        .map_err(|e| DecoderError::IoError(format!("{display_path}: {e}")))?;

    file.seek(SeekFrom::Start(0))
        .map_err(|e| DecoderError::IoError(format!("{display_path}: {e}")))?;

    let sniffed_container = sniff_magic_bytes(&magic[..bytes_read]);

    let mut hint = Hint::new();
    if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
        hint.with_extension(ext);
    }

    let stream = MediaSourceStream::new(Box::new(file), MediaSourceStreamOptions::default());

    Ok(OpenedSource {
        file_path: display_path,
        stream,
        hint,
        sniffed_container,
    })
}

/// Inspects the leading bytes of a stream for standard container signatures.
#[must_use]
pub fn sniff_magic_bytes(buf: &[u8]) -> Option<ContainerType> {
    if buf.len() >= 12 && (&buf[0..4] == b"RIFF" || &buf[0..4] == b"RF64") && &buf[8..12] == b"WAVE"
    {
        return Some(ContainerType::Wav);
    }
    if buf.len() >= 4 && &buf[0..4] == b"fLaC" {
        return Some(ContainerType::Flac);
    }
    if buf.len() >= 4 && &buf[0..4] == b"OggS" {
        return Some(ContainerType::Ogg);
    }
    if buf.len() >= 3 && &buf[0..3] == b"ID3" {
        return Some(ContainerType::Mp3);
    }
    if buf.len() >= 2 && buf[0] == 0xFF && (buf[1] & 0xE0) == 0xE0 {
        return Some(ContainerType::Mp3);
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_sniff_wav_magic() {
        let wav_hdr = b"RIFF\x24\x00\x00\x00WAVEfmt ";
        assert_eq!(sniff_magic_bytes(wav_hdr), Some(ContainerType::Wav));
    }

    #[test]
    fn test_sniff_flac_magic() {
        let flac_hdr = b"fLaC\x00\x00\x00\x22";
        assert_eq!(sniff_magic_bytes(flac_hdr), Some(ContainerType::Flac));
    }

    #[test]
    fn test_sniff_ogg_magic() {
        let ogg_hdr = b"OggS\x00\x02\x00\x00";
        assert_eq!(sniff_magic_bytes(ogg_hdr), Some(ContainerType::Ogg));
    }

    #[test]
    fn test_sniff_mp3_id3_and_sync() {
        let id3_hdr = b"ID3\x03\x00\x00\x00";
        assert_eq!(sniff_magic_bytes(id3_hdr), Some(ContainerType::Mp3));

        let sync_hdr = [0xFF, 0xFB, 0x90, 0x64];
        assert_eq!(sniff_magic_bytes(&sync_hdr), Some(ContainerType::Mp3));
    }

    #[test]
    fn test_sniff_unknown_bytes() {
        let unknown = b"NOT_AUDIO_DATA";
        assert_eq!(sniff_magic_bytes(unknown), None);
    }

    #[test]
    fn test_open_missing_file_returns_file_not_found() {
        let path = Path::new("nonexistent_sonar_test_file_12345.wav");
        let res = open_audio_source(path);
        assert!(matches!(res, Err(DecoderError::FileNotFound(_))));
    }
}
