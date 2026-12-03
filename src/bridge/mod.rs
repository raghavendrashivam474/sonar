//! # SONAR — Flutter Rust Bridge (FRB v2) Integration Boundary
//!
//! Exposes thread-safe, DTO-isolated C-ABI entry points for the Flutter
//! presentation layer. Raw PCM buffers are strictly prohibited from crossing
//! this boundary.

pub mod api;
pub mod dto;
pub mod service;

pub use api::*;
pub use dto::*;
pub use service::BridgeService;
