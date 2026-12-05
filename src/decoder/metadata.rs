//! # SONAR — Audio File Metadata & Track Information
//!
//! Application-owned metadata structures for container, codec, and tag information.
//! All fields are optional where the source does not provide reliable data.

/// Identifies the container format of an audio file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ContainerType {
    Wav,
    Flac,
    Ogg,
    Mp3,
    Unknown(String),
}

impl std::fmt::Display for ContainerType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Wav => write!(f, "WAV"),
            Self::Flac => write!(f, "FLAC"),
            Self::Ogg => write!(f, "OGG"),
            Self::Mp3 => write!(f, "MP3"),
            Self::Unknown(name) => write!(f, "{name}"),
        }
    }
}

/// Identifies the audio codec used within a container.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CodecType {
    Pcm,
    Flac,
    Mp3,
    Vorbis,
    Unknown(String),
}

impl std::fmt::Display for CodecType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Pcm => write!(f, "PCM"),
            Self::Flac => write!(f, "FLAC"),
            Self::Mp3 => write!(f, "MP3"),
            Self::Vorbis => write!(f, "Vorbis"),
            Self::Unknown(name) => write!(f, "{name}"),
        }
    }
}

/// Audio track parameters extracted from the stream header.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrackInfo {
    /// Track index within the container.
    pub track_index: usize,
    /// Audio codec identifier.
    pub codec: CodecType,
    /// Sample rate in Hz.
    pub sample_rate: u32,
    /// Number of audio channels.
    pub channels: u16,
    /// Bit depth, if meaningful and available for this codec.
    pub bit_depth: Option<u32>,
    /// Channel layout description, if available.
    pub channel_layout: Option<String>,
}

/// Metadata tags extracted from the audio file, if present.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct AudioTags {
    /// Track title (e.g. from TIT2 / TITLE).
    pub title: Option<String>,
    /// Credited track artist (e.g. from TPE1 / ARTIST).
    pub artist: Option<String>,
    /// Album title (e.g. from TALB / ALBUM).
    pub album: Option<String>,
    /// Album artist / band (e.g. from TPE2 / ALBUMARTIST).
    pub album_artist: Option<String>,
    /// Track sequence number on disc (parsed integer, > 0).
    pub track_number: Option<u32>,
    /// Disc number for multi-disc releases (parsed integer, > 0).
    pub disc_number: Option<u32>,
    /// Genre description (e.g. from TCON / GENRE).
    pub genre: Option<String>,
    /// Release year (4-digit, 1000..=9999).
    pub year: Option<u32>,
    /// Raw date string from tag (e.g. "2001-03-12").
    pub raw_date: Option<String>,
}

/// Complete audio file inspection result.
#[derive(Debug, Clone, PartialEq)]
pub struct AudioFileMetadata {
    /// Source file path.
    pub file_path: String,
    /// Container format.
    pub container: ContainerType,
    /// Selected audio track information.
    pub track: TrackInfo,
    /// Metadata tags, if available.
    pub tags: AudioTags,
    /// Estimated duration in seconds, if reliably available.
    pub duration_seconds: Option<f64>,
    /// Total frame count, if reliably available.
    pub total_frames: Option<u64>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_container_display() {
        assert_eq!(ContainerType::Wav.to_string(), "WAV");
        assert_eq!(ContainerType::Flac.to_string(), "FLAC");
        assert_eq!(ContainerType::Ogg.to_string(), "OGG");
        assert_eq!(ContainerType::Mp3.to_string(), "MP3");
        assert_eq!(ContainerType::Unknown("AIFF".into()).to_string(), "AIFF");
    }

    #[test]
    fn test_codec_display() {
        assert_eq!(CodecType::Pcm.to_string(), "PCM");
        assert_eq!(CodecType::Vorbis.to_string(), "Vorbis");
    }

    #[test]
    fn test_audio_tags_default() {
        let tags = AudioTags::default();
        assert!(tags.title.is_none());
        assert!(tags.artist.is_none());
        assert!(tags.album.is_none());
        assert!(tags.album_artist.is_none());
        assert!(tags.track_number.is_none());
        assert!(tags.disc_number.is_none());
        assert!(tags.genre.is_none());
        assert!(tags.year.is_none());
        assert!(tags.raw_date.is_none());
    }
}
