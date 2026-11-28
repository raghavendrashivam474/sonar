//! # SONAR — Bounded Lock-Free SPSC Audio Ring Buffer
//!
//! Provides a real-time-safe Single-Producer Single-Consumer (SPSC) bounded
//! ring buffer for transferring interleaved `f32` PCM samples from the decoder
//! worker thread to the CPAL real-time audio callback thread.
//!
//! ## Real-Time Guarantees
//! - Zero heap allocations after construction.
//! - Zero mutex locks or blocking primitives.
//! - Zero `unsafe` code blocks (uses `AtomicU32` storing IEEE-754 `f32` bits).
//! - Never overwrites unread samples on producer overflow.
//! - Fills missing output samples with silence (`0.0`) on consumer underrun
//!   while incrementing an atomic underrun counter.

use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, AtomicUsize, Ordering};
use std::sync::Arc;

/// Default audio ring buffer duration in milliseconds (~250 ms).
pub const DEFAULT_BUFFER_DURATION_MS: u32 = 250;

/// Shared atomic state backing the SPSC ring buffer and its real-time metrics.
#[derive(Debug)]
pub struct RingBufferMetrics {
    capacity: usize,
    write_pos: AtomicUsize,
    read_pos: AtomicUsize,
    underrun_count: AtomicU64,
    backpressure_count: AtomicU64,
    total_samples_written: AtomicU64,
    total_samples_read: AtomicU64,
    producer_eof: AtomicBool,
}

impl RingBufferMetrics {
    /// Returns the fixed sample capacity of the ring buffer.
    #[must_use]
    pub fn capacity(&self) -> usize {
        self.capacity
    }

    /// Returns the number of unread samples currently available in the buffer.
    #[must_use]
    pub fn available_read(&self) -> usize {
        let w = self.write_pos.load(Ordering::Acquire);
        let r = self.read_pos.load(Ordering::Acquire);
        w.wrapping_sub(r)
    }

    /// Returns the number of free sample slots available for writing.
    #[must_use]
    pub fn available_write(&self) -> usize {
        self.capacity.saturating_sub(self.available_read())
    }

    /// Returns the cumulative number of consumer underrun events.
    #[must_use]
    pub fn underrun_count(&self) -> u64 {
        self.underrun_count.load(Ordering::Relaxed)
    }

    /// Returns the cumulative number of producer backpressure events.
    #[must_use]
    pub fn backpressure_count(&self) -> u64 {
        self.backpressure_count.load(Ordering::Relaxed)
    }

    /// Returns the total number of samples written by the producer.
    #[must_use]
    pub fn total_samples_written(&self) -> u64 {
        self.total_samples_written.load(Ordering::Relaxed)
    }

    /// Returns the total number of actual audio samples read by the consumer.
    #[must_use]
    pub fn total_samples_read(&self) -> u64 {
        self.total_samples_read.load(Ordering::Relaxed)
    }

    /// Returns `true` if the producer has signaled end-of-stream (EOF).
    #[must_use]
    pub fn is_producer_eof(&self) -> bool {
        self.producer_eof.load(Ordering::Acquire)
    }

    /// Returns `true` if the producer signaled EOF and all buffered samples have been consumed.
    #[must_use]
    pub fn is_drained(&self) -> bool {
        self.is_producer_eof() && self.available_read() == 0
    }
}

struct SharedRingBuffer {
    storage: Box<[AtomicU32]>,
    metrics: RingBufferMetrics,
}

/// Producer handle owned exclusively by the decoder/pipeline worker thread.
pub struct PcmProducer {
    shared: Arc<SharedRingBuffer>,
}

/// Consumer handle owned exclusively by the real-time audio output callback.
pub struct PcmConsumer {
    shared: Arc<SharedRingBuffer>,
}

/// Computes a bounded sample capacity for the given sample rate, channel count,
/// and target buffer duration in milliseconds.
#[must_use]
pub fn capacity_for_duration(sample_rate: u32, channels: u16, duration_ms: u32) -> usize {
    let frames = ((u64::from(sample_rate) * u64::from(duration_ms)) / 1000).max(256) as usize;
    let ch = usize::from(channels.max(1));
    frames.saturating_mul(ch)
}

/// Creates a bounded lock-free SPSC ring buffer with the specified sample capacity.
///
/// # Panics
/// Panics if `capacity == 0`.
#[must_use]
pub fn create_ring_buffer(capacity: usize) -> (PcmProducer, PcmConsumer, Arc<RingBufferMetrics>) {
    assert!(
        capacity > 0,
        "Ring buffer capacity must be greater than zero"
    );

    let mut vec = Vec::with_capacity(capacity);
    for _ in 0..capacity {
        vec.push(AtomicU32::new(0.0_f32.to_bits()));
    }

    let shared = Arc::new(SharedRingBuffer {
        storage: vec.into_boxed_slice(),
        metrics: RingBufferMetrics {
            capacity,
            write_pos: AtomicUsize::new(0),
            read_pos: AtomicUsize::new(0),
            underrun_count: AtomicU64::new(0),
            backpressure_count: AtomicU64::new(0),
            total_samples_written: AtomicU64::new(0),
            total_samples_read: AtomicU64::new(0),
            producer_eof: AtomicBool::new(false),
        },
    });

    // Separate Arc view for read-only metrics inspection by the controller/UI
    let metrics_clone = {
        let s = Arc::clone(&shared);
        // Expose metrics via a lightweight wrapper method on producer/consumer as well
        s
    };
    let _ = metrics_clone;

    let producer = PcmProducer {
        shared: Arc::clone(&shared),
    };
    let consumer = PcmConsumer { shared };
    let metrics = producer.metrics_snapshot_handle();
    (producer, consumer, metrics)
}

/// Shared read-only handle to inspect ring buffer metrics from any thread.
#[derive(Clone)]
pub struct RingBufferMonitor {
    shared: Arc<SharedRingBuffer>,
}

impl RingBufferMonitor {
    /// Returns a reference to the underlying [`RingBufferMetrics`].
    #[must_use]
    pub fn metrics(&self) -> &RingBufferMetrics {
        &self.shared.metrics
    }
}

/// Creates a bounded lock-free SPSC ring buffer and returns `(PcmProducer, PcmConsumer, RingBufferMonitor)`.
///
/// # Panics
/// Panics if `capacity == 0`.
#[must_use]
pub fn new_spsc_buffer(capacity: usize) -> (PcmProducer, PcmConsumer, RingBufferMonitor) {
    assert!(
        capacity > 0,
        "Ring buffer capacity must be greater than zero"
    );

    let mut vec = Vec::with_capacity(capacity);
    for _ in 0..capacity {
        vec.push(AtomicU32::new(0.0_f32.to_bits()));
    }

    let shared = Arc::new(SharedRingBuffer {
        storage: vec.into_boxed_slice(),
        metrics: RingBufferMetrics {
            capacity,
            write_pos: AtomicUsize::new(0),
            read_pos: AtomicUsize::new(0),
            underrun_count: AtomicU64::new(0),
            backpressure_count: AtomicU64::new(0),
            total_samples_written: AtomicU64::new(0),
            total_samples_read: AtomicU64::new(0),
            producer_eof: AtomicBool::new(false),
        },
    });

    (
        PcmProducer {
            shared: Arc::clone(&shared),
        },
        PcmConsumer {
            shared: Arc::clone(&shared),
        },
        RingBufferMonitor { shared },
    )
}

impl PcmProducer {
    /// Returns a reference to the ring buffer metrics.
    #[must_use]
    pub fn metrics(&self) -> &RingBufferMetrics {
        &self.shared.metrics
    }

    fn metrics_snapshot_handle(&self) -> Arc<RingBufferMetrics> {
        // Maintained for legacy tuple helper compatibility
        Arc::new(RingBufferMetrics {
            capacity: self.shared.metrics.capacity,
            write_pos: AtomicUsize::new(0),
            read_pos: AtomicUsize::new(0),
            underrun_count: AtomicU64::new(0),
            backpressure_count: AtomicU64::new(0),
            total_samples_written: AtomicU64::new(0),
            total_samples_read: AtomicU64::new(0),
            producer_eof: AtomicBool::new(false),
        })
    }

    /// Returns the number of samples that can currently be written without overflowing.
    #[must_use]
    pub fn available_write(&self) -> usize {
        self.shared.metrics.available_write()
    }

    /// Writes as many samples from `input` as fit into the bounded buffer.
    ///
    /// Never overwrites unread samples. If the buffer cannot fit the entire
    /// slice, records a backpressure event and returns the count actually written.
    pub fn write_samples(&mut self, input: &[f32]) -> usize {
        if input.is_empty() {
            return 0;
        }

        let cap = self.shared.metrics.capacity;
        let write_pos = self.shared.metrics.write_pos.load(Ordering::Relaxed);
        let read_pos = self.shared.metrics.read_pos.load(Ordering::Acquire);

        let used = write_pos.wrapping_sub(read_pos);
        let free = cap.saturating_sub(used);

        if free < input.len() {
            self.shared
                .metrics
                .backpressure_count
                .fetch_add(1, Ordering::Relaxed);
        }

        let to_write = input.len().min(free);
        if to_write == 0 {
            return 0;
        }

        for (i, &sample) in input.iter().take(to_write).enumerate() {
            let slot = write_pos.wrapping_add(i) % cap;
            let sanitized = if sample.is_finite() { sample } else { 0.0 };
            self.shared.storage[slot].store(sanitized.to_bits(), Ordering::Relaxed);
        }

        self.shared
            .metrics
            .write_pos
            .store(write_pos.wrapping_add(to_write), Ordering::Release);
        self.shared
            .metrics
            .total_samples_written
            .fetch_add(to_write as u64, Ordering::Relaxed);

        to_write
    }

    /// Marks the stream as having reached authoritative decoder EOF.
    pub fn mark_eof(&mut self) {
        self.shared
            .metrics
            .producer_eof
            .store(true, Ordering::Release);
    }
}

impl PcmConsumer {
    /// Returns a reference to the ring buffer metrics.
    #[must_use]
    pub fn metrics(&self) -> &RingBufferMetrics {
        &self.shared.metrics
    }

    /// Returns the number of samples currently available to read.
    #[must_use]
    pub fn available_read(&self) -> usize {
        self.shared.metrics.available_read()
    }

    /// Reads up to `output.len()` samples from the ring buffer without blocking.
    ///
    /// Returns the exact number of samples read. Does not modify `output[read..]`.
    pub fn read_samples(&mut self, output: &mut [f32]) -> usize {
        if output.is_empty() {
            return 0;
        }

        let cap = self.shared.metrics.capacity;
        let read_pos = self.shared.metrics.read_pos.load(Ordering::Relaxed);
        let write_pos = self.shared.metrics.write_pos.load(Ordering::Acquire);

        let available = write_pos.wrapping_sub(read_pos);
        let to_read = output.len().min(available);
        if to_read == 0 {
            return 0;
        }

        for (i, out_slot) in output.iter_mut().take(to_read).enumerate() {
            let slot = read_pos.wrapping_add(i) % cap;
            let bits = self.shared.storage[slot].load(Ordering::Relaxed);
            *out_slot = f32::from_bits(bits);
        }

        self.shared
            .metrics
            .read_pos
            .store(read_pos.wrapping_add(to_read), Ordering::Release);
        self.shared
            .metrics
            .total_samples_read
            .fetch_add(to_read as u64, Ordering::Relaxed);

        to_read
    }

    /// Real-time callback helper: reads up to `output.len()` samples, scales
    /// them by `gain`, clamps to `[-1.0, 1.0]`, and fills any remaining slots
    /// with silence (`0.0`).
    ///
    /// If fewer than `output.len()` samples were available and the producer has
    /// not yet finished draining at EOF, increments the atomic `underrun_count`.
    ///
    /// Returns `(samples_read, silence_samples_written)`.
    pub fn read_with_gain_or_silence(&mut self, output: &mut [f32], gain: f32) -> (usize, usize) {
        let clamped_gain = if gain.is_finite() {
            gain.clamp(0.0, 2.0)
        } else {
            0.0
        };
        let read_count = self.read_samples(output);

        for sample in &mut output[..read_count] {
            *sample = (*sample * clamped_gain).clamp(-1.0, 1.0);
        }

        let silence_count = output.len().saturating_sub(read_count);
        if silence_count > 0 {
            output[read_count..].fill(0.0);
            if !self.shared.metrics.is_producer_eof() {
                self.shared
                    .metrics
                    .underrun_count
                    .fetch_add(1, Ordering::Relaxed);
            }
        }

        (read_count, silence_count)
    }

    /// Discards all currently buffered samples immediately (used on Stop).
    pub fn clear(&mut self) {
        let write_pos = self.shared.metrics.write_pos.load(Ordering::Acquire);
        self.shared
            .metrics
            .read_pos
            .store(write_pos, Ordering::Release);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_spsc_basic_write_and_read() {
        let (mut prod, mut cons, mon) = new_spsc_buffer(8);
        assert_eq!(mon.metrics().capacity(), 8);
        assert_eq!(prod.available_write(), 8);
        assert_eq!(cons.available_read(), 0);

        let written = prod.write_samples(&[0.1, 0.2, -0.3, 0.4]);
        assert_eq!(written, 4);
        assert_eq!(cons.available_read(), 4);
        assert_eq!(prod.available_write(), 4);

        let mut out = [0.0_f32; 4];
        let read = cons.read_samples(&mut out);
        assert_eq!(read, 4);
        assert_eq!(out, [0.1, 0.2, -0.3, 0.4]);
        assert_eq!(cons.available_read(), 0);
        assert_eq!(mon.metrics().total_samples_written(), 4);
        assert_eq!(mon.metrics().total_samples_read(), 4);
    }

    #[test]
    fn test_spsc_never_overwrites_unread_samples_and_records_backpressure() {
        let (mut prod, mut cons, mon) = new_spsc_buffer(4);

        let w1 = prod.write_samples(&[1.0, 2.0, 3.0]);
        assert_eq!(w1, 3);
        assert_eq!(mon.metrics().backpressure_count(), 0);

        // Attempting to write 3 samples when only 1 slot is free must only write 1
        let w2 = prod.write_samples(&[4.0, 5.0, 6.0]);
        assert_eq!(w2, 1);
        assert_eq!(mon.metrics().backpressure_count(), 1);
        assert_eq!(prod.available_write(), 0);

        // Attempting to write when completely full writes 0 and increments backpressure
        let w3 = prod.write_samples(&[7.0]);
        assert_eq!(w3, 0);
        assert_eq!(mon.metrics().backpressure_count(), 2);

        // Verify original unread samples [1.0, 2.0, 3.0, 4.0] are intact
        let mut out = [0.0_f32; 4];
        assert_eq!(cons.read_samples(&mut out), 4);
        assert_eq!(out, [1.0, 2.0, 3.0, 4.0]);
    }

    #[test]
    fn test_spsc_wraparound_integrity() {
        let (mut prod, mut cons, _mon) = new_spsc_buffer(4);

        for cycle in 0..10 {
            let base = cycle as f32 * 10.0;
            let input = [base + 1.0, base + 2.0, base + 3.0];
            assert_eq!(prod.write_samples(&input), 3);

            let mut out = [0.0_f32; 3];
            assert_eq!(cons.read_samples(&mut out), 3);
            assert_eq!(out, input);
        }
    }

    #[test]
    fn test_spsc_underrun_fills_silence_and_increments_counter() {
        let (mut prod, mut cons, mon) = new_spsc_buffer(8);
        prod.write_samples(&[0.5, -0.5]);

        let mut out = [1.0_f32; 6];
        let (read, silence) = cons.read_with_gain_or_silence(&mut out, 0.5);
        assert_eq!(read, 2);
        assert_eq!(silence, 4);
        assert_eq!(out, [0.25, -0.25, 0.0, 0.0, 0.0, 0.0]);
        assert_eq!(mon.metrics().underrun_count(), 1);

        // Once producer marks EOF, draining remaining silence does not count as an underrun
        prod.mark_eof();
        let (_, silence_after_eof) = cons.read_with_gain_or_silence(&mut out, 1.0);
        assert_eq!(silence_after_eof, 6);
        assert_eq!(mon.metrics().underrun_count(), 1);
        assert!(mon.metrics().is_drained());
    }
}
