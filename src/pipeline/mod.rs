//! # SONAR — Audio Processing & Buffering Pipeline (S4.1)
//!
//! Connects the S3 decoder output (`PcmChunk`) to the real-time audio output
//! callback via [`PcmAdapter`] and the lock-free bounded SPSC [`ring_buffer`].

pub mod adapter;
pub mod ring_buffer;

pub use adapter::{f32_to_i16, f32_to_u16, PcmAdapter};
pub use ring_buffer::{
    capacity_for_duration, create_ring_buffer, new_spsc_buffer, PcmConsumer, PcmProducer,
    RingBufferMetrics, RingBufferMonitor, DEFAULT_BUFFER_DURATION_MS,
};
