//! # SONAR — PCM Channel, Sample-Rate, and Format Adapter
//!
//! Bridges decoded [`PcmChunk`] data from the S3 decoder to the target
//! output stream's [`PcmFormat`] (sample rate and channel count), while
//! preserving sample validity and continuity across chunk boundaries.

use crate::decoder::{PcmChunk, PcmFormat};

/// Stateful PCM adapter that converts decoded chunks from a source [`PcmFormat`]
/// into a target output [`PcmFormat`].
///
/// ## Capabilities
/// - **Channel adaptation**:
///   - Mono (`1`) -> Stereo (`2`): duplicates mono sample to `[L, R]`.
///   - Stereo (`2`) -> Mono (`1`): averages `0.5 * (L + R)`.
///   - Identical channel count (`N -> N`): direct passthrough.
///   - Multi-channel (`N > 2`) -> Stereo (`2`): normalized energy-preserving
///     mixdown across all source channels so no channel is silently dropped.
///   - Multi-channel (`N > 2`) -> Mono (`1`): arithmetic mean of all channels.
/// - **Sample-rate adaptation**:
///   - Matching sample rate: exact zero-interpolation passthrough.
///   - Differing sample rate (e.g., 44.1 kHz -> 48 kHz): continuous stateful
///     linear interpolation across chunk boundaries.
#[derive(Debug, Clone)]
pub struct PcmAdapter {
    target_format: PcmFormat,
    resample_phase: f64,
    prev_frame: Vec<f32>,
    channel_scratch: Vec<f32>,
}

impl PcmAdapter {
    /// Creates a new [`PcmAdapter`] targeting the specified output [`PcmFormat`].
    #[must_use]
    pub fn new(target_format: PcmFormat) -> Self {
        Self {
            target_format,
            resample_phase: 0.0,
            prev_frame: Vec::new(),
            channel_scratch: Vec::new(),
        }
    }

    /// Returns the target output [`PcmFormat`].
    #[must_use]
    pub fn target_format(&self) -> &PcmFormat {
        &self.target_format
    }

    /// Resets stateful resampling history (used on Stop or track change).
    pub fn reset(&mut self) {
        self.resample_phase = 0.0;
        self.prev_frame.clear();
    }

    /// Adapts a decoded [`PcmChunk`] into `out_samples` formatted for `target_format`,
    /// and optionally extracts a mono downmix into `out_mono_analysis` for FFT visualization.
    pub fn adapt_chunk(
        &mut self,
        chunk: &PcmChunk,
        out_samples: &mut Vec<f32>,
        mut out_mono_analysis: Option<&mut Vec<f32>>,
    ) {
        out_samples.clear();
        if let Some(ref mut mono_buf) = out_mono_analysis {
            mono_buf.clear();
        }

        if chunk.frames == 0 || chunk.samples.is_empty() {
            return;
        }

        let src_channels = usize::from(chunk.format.channels.max(1));
        let dst_channels = usize::from(self.target_format.channels.max(1));

        // Optional mono tap for spectrum visualization (computed from source frames)
        if let Some(mono_buf) = out_mono_analysis {
            mono_buf.reserve(chunk.frames);
            for frame in chunk.samples.chunks_exact(src_channels) {
                let sum: f32 = frame
                    .iter()
                    .map(|&s| if s.is_finite() { s } else { 0.0 })
                    .sum();
                mono_buf.push((sum / src_channels as f32).clamp(-1.0, 1.0));
            }
        }

        // Step 1: Channel adaptation into channel_scratch (or direct if no resampling needed)
        let needs_resample = chunk.format.sample_rate != self.target_format.sample_rate
            && chunk.format.sample_rate > 0
            && self.target_format.sample_rate > 0;

        if !needs_resample {
            adapt_channels_slice(
                &chunk.samples,
                chunk.frames,
                src_channels,
                dst_channels,
                out_samples,
            );
            return;
        }

        self.channel_scratch.clear();
        adapt_channels_slice(
            &chunk.samples,
            chunk.frames,
            src_channels,
            dst_channels,
            &mut self.channel_scratch,
        );

        // Step 2: Stateful linear interpolation resampling across chunk boundaries
        let step = f64::from(chunk.format.sample_rate) / f64::from(self.target_format.sample_rate);
        let src_frames = chunk.frames;

        if self.prev_frame.len() != dst_channels {
            self.prev_frame.clear();
            self.prev_frame
                .extend_from_slice(&self.channel_scratch[0..dst_channels]);
            self.resample_phase = 0.0;
        }

        let estimated_out_frames = ((src_frames as f64 / step).ceil() as usize).saturating_add(2);
        out_samples.reserve(estimated_out_frames.saturating_mul(dst_channels));

        // Frame index -1.0 corresponds to `self.prev_frame` (last frame of previous chunk),
        // Frame index 0.0..=(src_frames - 1) corresponds to `self.channel_scratch`.
        while self.resample_phase < (src_frames - 1) as f64 {
            let frac_pos = self.resample_phase;
            let idx_floor = frac_pos.floor() as isize;
            let alpha = (frac_pos - (idx_floor as f64)) as f32;

            #[allow(clippy::needless_range_loop)]
            // dst may exceed src length for upmix fill; enumerate() would truncate
            for ch in 0..dst_channels {
                let s0 = if idx_floor < 0 {
                    self.prev_frame[ch]
                } else {
                    self.channel_scratch[(idx_floor as usize) * dst_channels + ch]
                };
                let idx_next = (idx_floor + 1).clamp(0, (src_frames - 1) as isize) as usize;
                let s1 = self.channel_scratch[idx_next * dst_channels + ch];
                let interpolated = s0 + alpha * (s1 - s0);
                out_samples.push(interpolated.clamp(-1.0, 1.0));
            }

            self.resample_phase += step;
        }

        // Save last frame of current chunk and shift phase relative to next chunk start
        let last_frame_start = (src_frames - 1) * dst_channels;
        self.prev_frame.clear();
        self.prev_frame.extend_from_slice(
            &self.channel_scratch[last_frame_start..last_frame_start + dst_channels],
        );
        self.resample_phase -= src_frames as f64;
    }
}

/// Adapts interleaved `src` samples from `src_channels` to `dst_channels`,
/// clamping each output sample to `[-1.0, 1.0]`.
fn adapt_channels_slice(
    src: &[f32],
    frames: usize,
    src_channels: usize,
    dst_channels: usize,
    out: &mut Vec<f32>,
) {
    out.reserve(frames.saturating_mul(dst_channels));

    if src_channels == dst_channels {
        for &s in src.iter().take(frames * src_channels) {
            let clean = if s.is_finite() {
                s.clamp(-1.0, 1.0)
            } else {
                0.0
            };
            out.push(clean);
        }
        return;
    }

    if src_channels == 1 && dst_channels == 2 {
        for &mono in src.iter().take(frames) {
            let clean = if mono.is_finite() {
                mono.clamp(-1.0, 1.0)
            } else {
                0.0
            };
            out.push(clean);
            out.push(clean);
        }
        return;
    }

    if src_channels == 2 && dst_channels == 1 {
        for frame in src.chunks_exact(src_channels).take(frames) {
            let l = if frame[0].is_finite() { frame[0] } else { 0.0 };
            let r = if frame[1].is_finite() { frame[1] } else { 0.0 };
            out.push((0.5 * (l + r)).clamp(-1.0, 1.0));
        }
        return;
    }

    // General multi-channel conversion without silently discarding extra channels
    for frame in src.chunks_exact(src_channels).take(frames) {
        if dst_channels == 1 {
            let sum: f32 = frame
                .iter()
                .map(|&s| if s.is_finite() { s } else { 0.0 })
                .sum();
            out.push((sum / src_channels as f32).clamp(-1.0, 1.0));
        } else if dst_channels == 2 {
            // Fold all even channels into Left and all odd channels into Right,
            // normalized by contributors per side so no channel is lost.
            let mut left_sum = 0.0_f32;
            let mut right_sum = 0.0_f32;
            let mut left_count = 0usize;
            let mut right_count = 0usize;
            for (ch_idx, &sample) in frame.iter().enumerate() {
                let s = if sample.is_finite() { sample } else { 0.0 };
                if ch_idx % 2 == 0 {
                    left_sum += s;
                    left_count += 1;
                } else {
                    right_sum += s;
                    right_count += 1;
                }
            }
            let l = left_sum / (left_count.max(1) as f32);
            let r = right_sum / (right_count.max(1) as f32);
            out.push(l.clamp(-1.0, 1.0));
            out.push(r.clamp(-1.0, 1.0));
        } else {
            // Target has more channels than source (e.g., Stereo -> 4ch):
            // copy available channels and distribute mono average to remaining channels.
            let sum: f32 = frame
                .iter()
                .map(|&s| if s.is_finite() { s } else { 0.0 })
                .sum();
            let avg = (sum / src_channels as f32).clamp(-1.0, 1.0);
            #[allow(clippy::needless_range_loop)]
            // dst may exceed src length for upmix fill; enumerate() would truncate
            for ch in 0..dst_channels {
                if ch < src_channels {
                    let s = if frame[ch].is_finite() {
                        frame[ch].clamp(-1.0, 1.0)
                    } else {
                        0.0
                    };
                    out.push(s);
                } else {
                    out.push(avg);
                }
            }
        }
    }
}

/// Converts a normalized `f32` sample (`[-1.0, 1.0]`) to signed 16-bit PCM (`i16`).
#[inline]
#[must_use]
pub fn f32_to_i16(sample: f32) -> i16 {
    let clamped = if sample.is_finite() {
        sample.clamp(-1.0, 1.0)
    } else {
        0.0
    };
    if clamped >= 0.0 {
        (clamped * f32::from(i16::MAX)).round() as i16
    } else {
        (clamped * -(f32::from(i16::MIN))).round() as i16
    }
}

/// Converts a normalized `f32` sample (`[-1.0, 1.0]`) to unsigned 16-bit PCM (`u16`).
#[inline]
#[must_use]
pub fn f32_to_u16(sample: f32) -> u16 {
    let clamped = if sample.is_finite() {
        sample.clamp(-1.0, 1.0)
    } else {
        0.0
    };
    (((clamped + 1.0) * 0.5) * f32::from(u16::MAX)).round() as u16
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_mono_to_stereo_adaptation() {
        let src_fmt = PcmFormat::new(44100, 1);
        let dst_fmt = PcmFormat::new(44100, 2);
        let chunk = PcmChunk::new(src_fmt, vec![0.25, -0.75, 0.5], 3, 0).unwrap();

        let mut adapter = PcmAdapter::new(dst_fmt);
        let mut out = Vec::new();
        let mut mono = Vec::new();
        adapter.adapt_chunk(&chunk, &mut out, Some(&mut mono));

        assert_eq!(out, vec![0.25, 0.25, -0.75, -0.75, 0.5, 0.5]);
        assert_eq!(mono, vec![0.25, -0.75, 0.5]);
    }

    #[test]
    fn test_stereo_to_mono_adaptation() {
        let src_fmt = PcmFormat::new(48000, 2);
        let dst_fmt = PcmFormat::new(48000, 1);
        let chunk = PcmChunk::new(src_fmt, vec![0.8, 0.2, -0.6, -0.2], 2, 0).unwrap();

        let mut adapter = PcmAdapter::new(dst_fmt);
        let mut out = Vec::new();
        adapter.adapt_chunk(&chunk, &mut out, None);

        assert_eq!(out.len(), 2);
        assert!((out[0] - 0.5).abs() < 1e-6);
        assert!((out[1] - (-0.4)).abs() < 1e-6);
    }

    #[test]
    fn test_multichannel_to_stereo_preserves_all_channels() {
        let src_fmt = PcmFormat::new(48000, 4);
        let dst_fmt = PcmFormat::new(48000, 2);
        // Ch0=0.0, Ch1=0.0, Ch2=0.8 (rear left), Ch3=0.4 (rear right)
        let chunk = PcmChunk::new(src_fmt, vec![0.0, 0.0, 0.8, 0.4], 1, 0).unwrap();

        let mut adapter = PcmAdapter::new(dst_fmt);
        let mut out = Vec::new();
        adapter.adapt_chunk(&chunk, &mut out, None);

        assert_eq!(out.len(), 2);
        // Rear channels must not be discarded; averaged with front channels
        assert!((out[0] - 0.4).abs() < 1e-6);
        assert!((out[1] - 0.2).abs() < 1e-6);
    }

    #[test]
    fn test_sample_rate_resampling_44100_to_48000_continuity() {
        let src_fmt = PcmFormat::new(44100, 1);
        let dst_fmt = PcmFormat::new(48000, 1);
        let mut adapter = PcmAdapter::new(dst_fmt);

        // Feed two consecutive chunks totaling 44100 frames (1 second)
        let chunk1 = PcmChunk::new(src_fmt.clone(), vec![0.5; 22050], 22050, 0).unwrap();
        let chunk2 = PcmChunk::new(src_fmt, vec![0.5; 22050], 22050, 22050).unwrap();

        let mut out1 = Vec::new();
        let mut out2 = Vec::new();
        adapter.adapt_chunk(&chunk1, &mut out1, None);
        adapter.adapt_chunk(&chunk2, &mut out2, None);

        let total_out = out1.len() + out2.len();
        // 1 second at 48000 Hz should be ~48000 samples (within 2 boundary frames)
        assert!(
            (total_out as isize - 48000).abs() <= 2,
            "Expected ~48000 resampled frames, got {total_out}"
        );
        assert!(out1
            .iter()
            .chain(out2.iter())
            .all(|&s| (s - 0.5).abs() < 1e-6));
    }

    #[test]
    fn test_sample_format_conversions_and_clamping() {
        assert_eq!(f32_to_i16(0.0), 0);
        assert_eq!(f32_to_i16(1.0), i16::MAX);
        assert_eq!(f32_to_i16(-1.0), i16::MIN);
        assert_eq!(f32_to_i16(2.5), i16::MAX); // Clamped
        assert_eq!(f32_to_u16(0.0), 32768);
        assert_eq!(f32_to_u16(-1.0), 0);
        assert_eq!(f32_to_u16(1.0), u16::MAX);
    }
}
