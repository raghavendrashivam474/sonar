//! # SONAR — Incremental Audio Stream Decoder
//!
//! Provides the primary [`FileDecoder`] implementing [`AudioDecoder`] for
//! non-blocking, packet-by-packet streaming of decoded 32-bit floating-point
//! interleaved PCM chunks without accumulating entire files into memory.

use crate::decoder::error::DecoderError;
use crate::decoder::format::{open_and_probe, ProbedTrackSession};
use crate::decoder::metadata::AudioFileMetadata;
use crate::decoder::pcm::{PcmChunk, PcmFormat};
use std::path::Path;
use symphonia::core::audio::{AudioBufferRef, SampleBuffer};
use symphonia::core::codecs::Decoder;
use symphonia::core::errors::Error as SymphoniaError;
use symphonia::core::formats::FormatReader;

/// Public trait defining the interface for incremental audio file decoders.
pub trait AudioDecoder {
    /// Returns the verified PCM format (sample rate, channels) of the stream.
    fn format(&self) -> &PcmFormat;

    /// Returns the complete probed metadata for the audio file.
    fn metadata(&self) -> &AudioFileMetadata;

    /// Returns the total frame count of the audio track, if known.
    fn total_frames(&self) -> Option<u64>;

    /// Decodes and returns the next chunk of PCM audio data.
    ///
    /// Returns `Ok(Some(chunk))` on success, `Ok(None)` on EOF, or `Err`
    /// on unrecoverable decode or I/O failure.
    fn next_chunk(&mut self) -> Result<Option<PcmChunk>, DecoderError>;
}

/// Concrete stream decoder for local audio files.
pub struct FileDecoder {
    reader: Box<dyn FormatReader>,
    decoder: Box<dyn Decoder>,
    track_id: u32,
    metadata: AudioFileMetadata,
    format: PcmFormat,
    sample_buf: Option<SampleBuffer<f32>>,
    current_frame_offset: u64,
    reached_eof: bool,
}

impl FileDecoder {
    /// Opens and probes an audio file, returning a streaming [`FileDecoder`].
    pub fn open(path: &Path) -> Result<Self, DecoderError> {
        let session = open_and_probe(path)?;
        Self::from_session(session)
    }

    pub(crate) fn from_session(session: ProbedTrackSession) -> Result<Self, DecoderError> {
        let format = PcmFormat::new(
            session.metadata.track.sample_rate,
            session.metadata.track.channels,
        );

        Ok(Self {
            reader: session.reader,
            decoder: session.decoder,
            track_id: session.track_id,
            metadata: session.metadata,
            format,
            sample_buf: None,
            current_frame_offset: 0,
            reached_eof: false,
        })
    }
}

/// Helper function to convert a decoded Symphonia `AudioBufferRef` into a SONAR `PcmChunk`
/// using disjoint field borrowing to satisfy the Rust borrow checker.
fn convert_audio_buffer(
    sample_buf_slot: &mut Option<SampleBuffer<f32>>,
    format: &PcmFormat,
    start_frame: u64,
    buf_ref: AudioBufferRef<'_>,
) -> Result<PcmChunk, DecoderError> {
    let n_frames = buf_ref.frames();
    if n_frames == 0 {
        return Ok(PcmChunk {
            format: format.clone(),
            samples: Vec::new(),
            frames: 0,
            start_frame,
        });
    }

    let spec = *buf_ref.spec();
    let n_samples = n_frames.saturating_mul(format.channels as usize);

    // Reuse existing sample_buf capacity or allocate a properly sized one.
    // SampleBuffer::capacity() returns the total sample count (frames * channels).
    let sample_buf =
        sample_buf_slot.get_or_insert_with(|| SampleBuffer::<f32>::new(n_frames as u64, spec));
    if sample_buf.capacity() < n_samples {
        *sample_buf = SampleBuffer::<f32>::new(n_frames as u64, spec);
    }

    sample_buf.copy_interleaved_ref(buf_ref);
    let raw_samples = sample_buf.samples();
    let samples_vec = raw_samples.to_vec();

    let chunk =
        PcmChunk::new(format.clone(), samples_vec, n_frames, start_frame).ok_or_else(|| {
            DecoderError::SampleConversionFailed(format!(
                "Inconsistent sample count: frames={}, channels={}",
                n_frames, format.channels
            ))
        })?;

    if !chunk.samples_are_finite() {
        return Err(DecoderError::CorruptedPacket(
            "Decoded samples contained NaN or Infinite values".into(),
        ));
    }

    Ok(chunk)
}

impl AudioDecoder for FileDecoder {
    fn format(&self) -> &PcmFormat {
        &self.format
    }

    fn metadata(&self) -> &AudioFileMetadata {
        &self.metadata
    }

    fn total_frames(&self) -> Option<u64> {
        self.metadata.total_frames
    }

    fn next_chunk(&mut self) -> Result<Option<PcmChunk>, DecoderError> {
        if self.reached_eof {
            return Ok(None);
        }

        loop {
            let packet = match self.reader.next_packet() {
                Ok(pkt) => pkt,
                Err(SymphoniaError::IoError(io_err)) => {
                    if io_err.kind() == std::io::ErrorKind::UnexpectedEof {
                        self.reached_eof = true;
                        return Ok(None);
                    }
                    return Err(DecoderError::IoError(format!(
                        "Read packet error: {io_err}"
                    )));
                }
                Err(SymphoniaError::ResetRequired) => {
                    self.decoder.reset();
                    continue;
                }
                Err(e) => {
                    return Err(DecoderError::CorruptedPacket(format!("Demuxer error: {e}")));
                }
            };

            // Only decode packets belonging to our selected audio track
            if packet.track_id() != self.track_id {
                continue;
            }

            match self.decoder.decode(&packet) {
                Ok(decoded) => {
                    let chunk = convert_audio_buffer(
                        &mut self.sample_buf,
                        &self.format,
                        self.current_frame_offset,
                        decoded,
                    )?;

                    if chunk.frames == 0 {
                        continue;
                    }

                    self.current_frame_offset = self
                        .current_frame_offset
                        .saturating_add(chunk.frames as u64);

                    return Ok(Some(chunk));
                }
                Err(SymphoniaError::DecodeError(msg)) => {
                    return Err(DecoderError::CorruptedPacket(msg.to_string()));
                }
                Err(SymphoniaError::ResetRequired) => {
                    self.decoder.reset();
                    continue;
                }
                Err(SymphoniaError::IoError(io_err)) => {
                    if io_err.kind() == std::io::ErrorKind::UnexpectedEof {
                        self.reached_eof = true;
                        return Ok(None);
                    }
                    return Err(DecoderError::IoError(format!(
                        "Decoder I/O error: {io_err}"
                    )));
                }
                Err(other) => {
                    return Err(DecoderError::CorruptedPacket(format!(
                        "Fatal decoding error: {other}"
                    )));
                }
            }
        }
    }
}
