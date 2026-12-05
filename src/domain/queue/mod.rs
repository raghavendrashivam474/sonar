//! # SONAR — Playback Queue Foundation
//!
//! Deterministic, independently testable playback queue subsystem.
//! Provides ordered entries, strong entry identity, and safe navigation.

pub mod model;
pub mod operations;

#[cfg(test)]
mod tests;

pub use model::{Queue, QueueEntry};
