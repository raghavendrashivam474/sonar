//! # SONAR — Live Spectrum Visualizer & Analyzer
//!
//! Processes tapped mono PCM samples into logarithmic frequency bins
//! with exponential decay smoothing for terminal rendering.

use crate::visualization::fft::{fft_radix2_in_place, make_hann_window};
use std::sync::mpsc::{Receiver, SyncSender};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};

/// Standard FFT window size for terminal visualization (1024 frames = ~23ms at 44.1kHz).
pub const FFT_SIZE: usize = 1024;
/// Number of discrete frequency bars displayed in the TUI visualizer.
pub const SPECTRUM_BARS: usize = 24;

const GLYPHS: [char; 8] = [' ', ' ', '▂', '▃', '▄', '▅', '▆', '▇'];

/// Thread-safe container holding current smoothed spectrum magnitudes (`0.0..=1.0`).
#[derive(Debug, Clone)]
pub struct SpectrumState {
    magnitudes: Arc<Mutex<[f32; SPECTRUM_BARS]>>,
}

impl SpectrumState {
    /// Creates a new zero-initialized spectrum state.
    #[must_use]
    pub fn new() -> Self {
        Self {
            magnitudes: Arc::new(Mutex::new([0.0; SPECTRUM_BARS])),
        }
    }

    /// Reads current spectrum magnitudes safely without blocking the UI.
    #[must_use]
    pub fn get_bars(&self) -> [f32; SPECTRUM_BARS] {
        self.magnitudes
            .lock()
            .map(|guard| *guard)
            .unwrap_or([0.0; SPECTRUM_BARS])
    }

    /// Renders current spectrum magnitudes as a unicode string bar graph.
    #[must_use]
    pub fn render_ascii_bars(&self) -> String {
        let bars = self.get_bars();
        bars.iter()
            .map(|&m| {
                let idx = ((m * 7.0).round() as usize).clamp(0, 7);
                GLYPHS[idx]
            })
            .collect()
    }
}

impl Default for SpectrumState {
    fn default() -> Self {
        Self::new()
    }
}

/// Background spectrum analyzer worker.
pub struct SpectrumAnalyzer {
    _join_handle: Option<JoinHandle<()>>,
    pub state: SpectrumState,
}

impl SpectrumAnalyzer {
    /// Spawns the spectrum analysis worker and returns `(SpectrumAnalyzer, SyncSender<Vec<f32>>)`.
    #[must_use]
    pub fn spawn() -> (Self, SyncSender<Vec<f32>>) {
        let (tx, rx) = std::sync::mpsc::sync_channel::<Vec<f32>>(8);
        let state = SpectrumState::new();
        let state_clone = state.clone();

        let handle = thread::Builder::new()
            .name("sonar-spectrum-analyzer".to_string())
            .spawn(move || {
                run_analyzer_loop(rx, state_clone);
            })
            .expect("Failed to spawn spectrum analyzer thread");

        (
            Self {
                _join_handle: Some(handle),
                state,
            },
            tx,
        )
    }
}

fn run_analyzer_loop(rx: Receiver<Vec<f32>>, state: SpectrumState) {
    let hann = make_hann_window(FFT_SIZE);
    let mut ring = vec![0.0_f32; FFT_SIZE];
    let mut re = vec![0.0_f32; FFT_SIZE];
    let mut im = vec![0.0_f32; FFT_SIZE];
    let mut smoothed = [0.0_f32; SPECTRUM_BARS];

    while let Ok(chunk) = rx.recv() {
        if chunk.is_empty() {
            continue;
        }

        // Shift ring buffer and copy new samples
        let n = chunk.len().min(FFT_SIZE);
        ring.copy_within(n..FFT_SIZE, 0);
        ring[FFT_SIZE - n..].copy_from_slice(&chunk[chunk.len() - n..]);

        // Apply Hann window
        for i in 0..FFT_SIZE {
            re[i] = ring[i] * hann[i];
            im[i] = 0.0;
        }

        // Compute FFT
        fft_radix2_in_place(&mut re, &mut im);

        // Compute magnitude and bucket logarithmically into 24 bins (20 Hz - 20 kHz)
        let half = FFT_SIZE / 2;
        let mut raw_bins = [0.0_f32; SPECTRUM_BARS];

        for (bar_idx, raw_bin) in raw_bins.iter_mut().enumerate() {
            let f_start = (bar_idx as f64 / SPECTRUM_BARS as f64).powi(2);
            let f_end = ((bar_idx + 1) as f64 / SPECTRUM_BARS as f64).powi(2);

            let k_start = ((f_start * (half as f64)) as usize).clamp(1, half - 1);
            let k_end = (((f_end * (half as f64)) as usize).max(k_start + 1)).min(half);

            let mut sum_mag = 0.0_f32;
            for k in k_start..k_end {
                let mag = (re[k] * re[k] + im[k] * im[k]).sqrt();
                sum_mag += mag;
            }
            let count = (k_end - k_start).max(1) as f32;
            let avg = sum_mag / count;

            // Logarithmic normalization (~dB scale)
            let norm = (avg / 20.0).clamp(0.0, 1.0);
            *raw_bin = norm;
        }

        // Exponential smoothing (fast rise, slow fall)
        for (i, &raw) in raw_bins.iter().enumerate() {
            if raw > smoothed[i] {
                smoothed[i] = raw; // Instant attack
            } else {
                smoothed[i] = (smoothed[i] * 0.7) + (raw * 0.3); // Smooth decay
            }
        }

        if let Ok(mut guard) = state.magnitudes.lock() {
            *guard = smoothed;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_hann_window_symmetry() {
        let w = make_hann_window(16);
        assert_eq!(w.len(), 16);
        assert_eq!(w[0], 0.0);
        assert!((w[8] - 1.0).abs() < 1e-6);
        assert!((w[1] - w[15]).abs() < 1e-6);
    }

    #[test]
    fn test_fft_impulse_response() {
        let mut re = vec![0.0_f32; 8];
        let mut im = vec![0.0_f32; 8];
        re[0] = 1.0; // Delta function

        fft_radix2_in_place(&mut re, &mut im);

        // Impulse should yield flat 1.0 across all frequency bins
        for i in 0..8 {
            let mag = (re[i] * re[i] + im[i] * im[i]).sqrt();
            assert!((mag - 1.0).abs() < 1e-5);
        }
    }

    #[test]
    fn test_spectrum_state_rendering() {
        let state = SpectrumState::new();
        assert_eq!(state.get_bars(), [0.0; SPECTRUM_BARS]);
        let ascii = state.render_ascii_bars();
        assert_eq!(ascii.chars().count(), SPECTRUM_BARS);
    }
}
