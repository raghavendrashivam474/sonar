//! # SONAR — Real-Time Audio Output Subsystem (S4.2)
//!
//! Exposes the [`AudioSink`] abstraction and production [`CpalAudioSink`]
//! managing the CPAL/WASAPI output stream and callback.

pub mod error;
pub mod stream;

pub use error::OutputError;
pub use stream::{
    select_best_config, AudioSink, CpalAudioSink, MockAudioSink, SharedAudioControls,
};
