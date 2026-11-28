//! # Integration Tests — Multi-Format Audio Decoding & PCM Pipeline
//!
//! Validates container probing, audio track selection, incremental decoding,
//! PCM sample normalization, and adverse error handling across WAV, FLAC,
//! MP3, and OGG formats without requiring audio hardware.

use sonar::decoder::{
    inspect_file, open_decoder, AudioDecoder, CodecType, ContainerType, DecoderError, PcmFormat,
};
use std::fs::File;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

fn fixture_path(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join(name)
}

fn unique_temp_path(suffix: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    std::env::temp_dir().join(format!("sonar_test_fixture_{nanos}_{suffix}"))
}

/// Helper to generate a valid, deterministic PCM WAV file in memory.
fn generate_pcm_wav_data(
    sample_rate: u32,
    channels: u16,
    num_frames: u32,
    freq_hz: f32,
) -> Vec<u8> {
    let bits_per_sample: u16 = 16;
    let block_align = channels * (bits_per_sample / 8);
    let byte_rate = sample_rate * u32::from(block_align);
    let data_size = num_frames * u32::from(block_align);
    let riff_size = 36 + data_size;

    let mut buf = Vec::with_capacity((44 + data_size) as usize);
    buf.extend_from_slice(b"RIFF");
    buf.extend_from_slice(&riff_size.to_le_bytes());
    buf.extend_from_slice(b"WAVE");
    buf.extend_from_slice(b"fmt ");
    buf.extend_from_slice(&16u32.to_le_bytes());
    buf.extend_from_slice(&1u16.to_le_bytes());
    buf.extend_from_slice(&channels.to_le_bytes());
    buf.extend_from_slice(&sample_rate.to_le_bytes());
    buf.extend_from_slice(&byte_rate.to_le_bytes());
    buf.extend_from_slice(&block_align.to_le_bytes());
    buf.extend_from_slice(&bits_per_sample.to_le_bytes());
    buf.extend_from_slice(b"data");
    buf.extend_from_slice(&data_size.to_le_bytes());

    for frame in 0..num_frames {
        let t = frame as f32 / sample_rate as f32;
        let sample_f32 = (2.0 * std::f32::consts::PI * freq_hz * t).sin();
        let sample_i16 = (sample_f32 * 32767.0) as i16;
        for _ in 0..channels {
            buf.extend_from_slice(&sample_i16.to_le_bytes());
        }
    }

    buf
}

#[test]
fn test_wav_container_inspection_and_stream_decoding() {
    let temp_file = unique_temp_path("test_tone.wav");
    let wav_bytes = generate_pcm_wav_data(48000, 2, 24000, 440.0); // 0.5 sec @ 48kHz stereo
    std::fs::write(&temp_file, wav_bytes).unwrap();

    // 1. Inspect metadata
    let meta = inspect_file(&temp_file).expect("WAV inspection must succeed");
    assert_eq!(meta.container, ContainerType::Wav);
    assert_eq!(meta.track.codec, CodecType::Pcm);
    assert_eq!(meta.track.sample_rate, 48000);
    assert_eq!(meta.track.channels, 2);
    assert_eq!(meta.track.bit_depth, Some(16));
    assert_eq!(meta.total_frames, Some(24000));
    assert!((meta.duration_seconds.unwrap() - 0.5).abs() < 1e-4);

    // 2. Incremental decoding
    let mut decoder = open_decoder(&temp_file).expect("Decoder must open WAV");
    assert_eq!(decoder.format(), &PcmFormat::new(48000, 2));

    let mut decoded_frames = 0;
    let mut chunk_count = 0;
    while let Some(chunk) = decoder.next_chunk().expect("Decoding chunk must succeed") {
        assert!(chunk.samples_are_finite());
        assert_eq!(chunk.format.sample_rate, 48000);
        assert_eq!(chunk.format.channels, 2);
        assert_eq!(chunk.samples.len(), chunk.frames * 2);
        assert_eq!(chunk.start_frame, decoded_frames as u64);
        for &s in &chunk.samples {
            assert!((-1.0..=1.0).contains(&s), "Sample {s} outside [-1.0, 1.0]");
        }
        decoded_frames += chunk.frames;
        chunk_count += 1;
    }

    assert_eq!(decoded_frames, 24000);
    assert!(chunk_count >= 1);
    assert_eq!(decoder.next_chunk().unwrap(), None);

    let _ = std::fs::remove_file(&temp_file);
}

#[test]
fn test_fixture_wav_decoding() {
    let path = fixture_path("sample.wav");
    if !path.exists() {
        return;
    }

    let meta = inspect_file(&path).expect("sample.wav inspection must succeed");
    assert_eq!(meta.container, ContainerType::Wav);
    assert_eq!(meta.track.codec, CodecType::Pcm);
    assert_eq!(meta.track.sample_rate, 44100);
    assert_eq!(meta.track.channels, 2);

    let mut decoder = open_decoder(&path).expect("sample.wav decoder must open");
    let mut total_frames = 0;
    while let Some(chunk) = decoder.next_chunk().expect("Chunk decode must succeed") {
        assert!(chunk.samples_are_finite());
        assert_eq!(chunk.samples.len(), chunk.frames * 2);
        total_frames += chunk.frames;
    }
    assert_eq!(total_frames, 11025);
}

#[test]
fn test_fixture_mp3_inspection_and_stream() {
    let path = fixture_path("sample.mp3");
    if !path.exists() {
        return;
    }

    let meta = inspect_file(&path).expect("sample.mp3 inspection must succeed");
    assert_eq!(meta.track.codec, CodecType::Mp3);
    assert_eq!(meta.track.sample_rate, 44100);
    assert_eq!(meta.track.channels, 2);

    let mut decoder = open_decoder(&path).expect("sample.mp3 decoder must open");
    let mut chunk_count = 0;
    let mut total_frames = 0;
    while let Some(chunk) = decoder.next_chunk().expect("MP3 decode must succeed") {
        assert!(chunk.samples_are_finite());
        assert_eq!(chunk.samples.len(), chunk.frames * 2);
        total_frames += chunk.frames;
        chunk_count += 1;
    }
    assert!(chunk_count >= 1);
    assert!(total_frames > 0);
}

#[test]
fn test_fixture_flac_inspection_and_stream() {
    let path = fixture_path("sample.flac");
    if !path.exists() {
        return;
    }

    let meta = inspect_file(&path).expect("sample.flac inspection must succeed");
    assert_eq!(meta.container, ContainerType::Flac);
    assert_eq!(meta.track.codec, CodecType::Flac);
    assert_eq!(meta.track.sample_rate, 44100);
    assert_eq!(meta.track.channels, 2);
    assert_eq!(meta.total_frames, Some(11025));

    let mut decoder = open_decoder(&path).expect("sample.flac decoder must open");
    assert_eq!(decoder.format(), &PcmFormat::new(44100, 2));

    let mut total_frames = 0;
    let mut chunk_count = 0;
    while let Some(chunk) = decoder.next_chunk().expect("FLAC decode must succeed") {
        assert!(chunk.samples_are_finite());
        assert_eq!(chunk.samples.len(), chunk.frames * 2);
        assert_eq!(chunk.start_frame, total_frames as u64);
        for &s in &chunk.samples {
            assert!((-1.0..=1.0).contains(&s), "Sample {s} outside [-1.0, 1.0]");
        }
        total_frames += chunk.frames;
        chunk_count += 1;
    }
    assert_eq!(total_frames, 11025);
    assert!(chunk_count >= 1);
    assert_eq!(decoder.next_chunk().unwrap(), None);
}

#[test]
fn test_fixture_ogg_inspection_and_stream() {
    let path = fixture_path("sample.ogg");
    if !path.exists() {
        return;
    }

    let meta = inspect_file(&path).expect("sample.ogg inspection must succeed");
    assert_eq!(meta.container, ContainerType::Ogg);
    assert_eq!(meta.track.codec, CodecType::Vorbis);
    assert_eq!(meta.track.sample_rate, 44100);
    assert_eq!(meta.track.channels, 2);

    let mut decoder = open_decoder(&path).expect("sample.ogg decoder must open");
    assert_eq!(decoder.format(), &PcmFormat::new(44100, 2));

    let mut total_frames = 0;
    let mut chunk_count = 0;
    while let Some(chunk) = decoder.next_chunk().expect("OGG decode must succeed") {
        assert!(chunk.samples_are_finite());
        assert_eq!(chunk.samples.len(), chunk.frames * 2);
        assert_eq!(chunk.start_frame, total_frames as u64);
        for &s in &chunk.samples {
            assert!((-1.0..=1.0).contains(&s), "Sample {s} outside [-1.0, 1.0]");
        }
        total_frames += chunk.frames;
        chunk_count += 1;
    }
    assert!(total_frames > 0);
    assert!(chunk_count >= 1);
    assert_eq!(decoder.next_chunk().unwrap(), None);
}

#[test]
fn test_missing_file_returns_file_not_found() {
    let missing_path = Path::new("nonexistent_test_audio_99999.wav");
    let err = inspect_file(missing_path).unwrap_err();
    assert!(matches!(err, DecoderError::FileNotFound(_)));
}

#[test]
fn test_empty_file_returns_empty_file_error() {
    let temp_file = unique_temp_path("empty.wav");
    File::create(&temp_file).unwrap();

    let err = inspect_file(&temp_file).unwrap_err();
    assert!(matches!(err, DecoderError::EmptyFile(_)));

    match open_decoder(&temp_file) {
        Err(DecoderError::EmptyFile(_)) => {}
        Err(e) => panic!("Expected EmptyFile, got {e:?}"),
        Ok(_) => panic!("Expected EmptyFile error, got Ok decoder"),
    }

    let _ = std::fs::remove_file(&temp_file);
}

#[test]
fn test_corrupted_garbage_file_fails_cleanly() {
    let temp_file = unique_temp_path("garbage.bin");
    let mut f = File::create(&temp_file).unwrap();
    f.write_all(&[0xDE, 0xAD, 0xBE, 0xEF, 0x00, 0x11, 0x22, 0x33])
        .unwrap();
    drop(f);

    let err = inspect_file(&temp_file).unwrap_err();
    assert!(matches!(err, DecoderError::UnsupportedContainer(_)));

    match open_decoder(&temp_file) {
        Err(DecoderError::UnsupportedContainer(_)) => {}
        Err(e) => panic!("Expected UnsupportedContainer, got {e:?}"),
        Ok(_) => panic!("Expected UnsupportedContainer error, got Ok decoder"),
    }

    let _ = std::fs::remove_file(&temp_file);
}

#[test]
fn test_truncated_wav_header_fails_cleanly() {
    let temp_file = unique_temp_path("truncated.wav");
    let mut f = File::create(&temp_file).unwrap();
    f.write_all(b"RIFF\x20\x00\x00\x00WAVE").unwrap();
    drop(f);

    let res = inspect_file(&temp_file);
    assert!(res.is_err(), "Truncated header must produce an error");

    let _ = std::fs::remove_file(&temp_file);
}

#[test]
fn test_truncated_flac_header_fails_cleanly() {
    let temp_file = unique_temp_path("truncated.flac");
    let mut f = File::create(&temp_file).unwrap();
    // Valid fLaC signature + partial STREAMINFO header
    f.write_all(&[0x66, 0x4C, 0x61, 0x43, 0x80, 0x00, 0x00, 0x22, 0x01, 0x00])
        .unwrap();
    drop(f);

    let res = inspect_file(&temp_file);
    assert!(res.is_err(), "Truncated FLAC must produce an error");

    let _ = std::fs::remove_file(&temp_file);
}

#[test]
fn test_corrupted_ogg_page_crc_fails_cleanly() {
    let temp_file = unique_temp_path("bad_crc.ogg");
    let mut f = File::create(&temp_file).unwrap();
    // Handcrafted Ogg page header with invalid CRC (zeros)
    f.write_all(&[
        0x4F, 0x67, 0x67, 0x53, 0x00, 0x02, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x34,
        0x12, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x01, 0x1E, 0x01, 0x76,
        0x6F, 0x72, 0x62, 0x69, 0x73, 0x00, 0x00, 0x00, 0x00, 0x02, 0x44, 0xAC, 0x00, 0x00, 0x00,
        0x00, 0x00, 0x00, 0x00, 0xFA, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0xB8, 0x01,
    ])
    .unwrap();
    drop(f);

    let res = inspect_file(&temp_file);
    assert!(res.is_err(), "Corrupted OGG CRC must produce an error");

    let _ = std::fs::remove_file(&temp_file);
}

#[test]
fn test_mono_wav_decoding_and_channel_invariants() {
    let temp_file = unique_temp_path("mono.wav");
    let wav_bytes = generate_pcm_wav_data(22050, 1, 4410, 880.0); // 0.2 sec mono
    std::fs::write(&temp_file, wav_bytes).unwrap();

    let meta = inspect_file(&temp_file).unwrap();
    assert_eq!(meta.track.channels, 1);
    assert_eq!(meta.track.channel_layout.as_deref(), Some("Mono"));

    let mut decoder = open_decoder(&temp_file).unwrap();
    assert_eq!(decoder.format(), &PcmFormat::new(22050, 1));

    let mut total_frames = 0;
    while let Some(chunk) = decoder.next_chunk().unwrap() {
        assert_eq!(chunk.format.channels, 1);
        assert_eq!(chunk.samples.len(), chunk.frames);
        total_frames += chunk.frames;
    }
    assert_eq!(total_frames, 4410);

    let _ = std::fs::remove_file(&temp_file);
}
