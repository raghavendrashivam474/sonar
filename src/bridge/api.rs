//! # SONAR — Bridge Public API
//!
//! Application-facing entry points exposed to Flutter through FRB v2.

use flutter_rust_bridge::frb;

/// Returns the operational SONAR engine and bridge version string.
#[frb(sync)]
pub fn bridge_version() -> String {
    format!("{} [Bridge: FRB v2.13.0]", crate::banner())
}