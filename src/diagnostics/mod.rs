//! # SONAR — Diagnostics Subsystem
//!
//! Provides diagnostic scanning and consolidation of host and device capabilities.

pub mod report;

use crate::audio::device::enumerate_output_devices;
use crate::audio::host::discover_hosts;
use crate::audio::AudioError;
use report::AudioSystemReport;

/// Inspects the host platform's audio subsystem and produces a structured `AudioSystemReport`.
///
/// Discovers all audio hosts, enumerates output devices on the default host, queries
/// default device configuration, and records any non-fatal device-level warnings.
pub fn inspect_audio_system() -> Result<AudioSystemReport, AudioError> {
    let hosts = discover_hosts();
    if hosts.is_empty() {
        return Err(AudioError::HostUnavailable(
            "No audio hosts registered on platform".into(),
        ));
    }

    let default_host = cpal::default_host();
    let backend_name = default_host.id().name().to_string();

    let mut warnings = Vec::new();

    let devices = match enumerate_output_devices(&default_host) {
        Ok(devs) => {
            if devs.is_empty() {
                warnings.push("No audio output devices discovered on default host.".into());
            }
            devs
        }
        Err(e) => {
            warnings.push(format!("Output device enumeration returned an error: {e}"));
            Vec::new()
        }
    };

    let default_device = devices.iter().find(|d| d.is_default).cloned();
    if default_device.is_none() && !devices.is_empty() {
        warnings.push("No default output device could be determined.".into());
    }

    // Collect device-specific warnings into system warnings
    for dev in &devices {
        for w in &dev.warnings {
            warnings.push(format!("{}: {}", dev.name, w));
        }
    }

    Ok(AudioSystemReport {
        platform: std::env::consts::OS.to_string(),
        architecture: std::env::consts::ARCH.to_string(),
        audio_backend: backend_name,
        hosts,
        devices,
        default_device,
        warnings,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_inspect_audio_system_succeeds() {
        let result = inspect_audio_system();
        assert!(
            result.is_ok(),
            "inspect_audio_system failed: {:?}",
            result.err()
        );
        let report = result.unwrap();
        assert!(!report.platform.is_empty());
        assert!(!report.architecture.is_empty());
        assert!(!report.audio_backend.is_empty());
        assert!(!report.hosts.is_empty());
    }
}
