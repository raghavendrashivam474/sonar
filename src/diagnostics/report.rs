//! # SONAR — Audio Diagnostics Report Model & Formatting
//!
//! Provides application-level data models and pure string formatters for
//! system diagnostics, device lists, and detailed capability reports.

use crate::audio::device::AudioDeviceInfo;
use crate::audio::host::HostInfo;

/// Consolidated diagnostic report of the system audio subsystem.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AudioSystemReport {
    /// Operating system platform name (e.g., "Windows").
    pub platform: String,
    /// Target CPU architecture (e.g., "x86_64").
    pub architecture: String,
    /// Active audio backend driver (e.g., "WASAPI").
    pub audio_backend: String,
    /// All discovered audio hosts and their status.
    pub hosts: Vec<HostInfo>,
    /// All enumerated audio output devices.
    pub devices: Vec<AudioDeviceInfo>,
    /// System default output device if resolved.
    pub default_device: Option<AudioDeviceInfo>,
    /// Aggregated non-fatal warnings encountered during discovery.
    pub warnings: Vec<String>,
}

impl AudioSystemReport {
    /// Returns true if an audio host is operational and at least one output device exists.
    #[must_use]
    pub fn is_healthy(&self) -> bool {
        let host_ok = self
            .hosts
            .iter()
            .any(|h| h.is_default && h.status.is_available());
        let device_ok = !self.devices.is_empty();
        host_ok && device_ok
    }

    /// Formats the output devices list (standard or verbose).
    #[must_use]
    pub fn format_devices(&self, verbose: bool) -> String {
        let mut out = String::new();
        out.push_str("AUDIO OUTPUT DEVICES\n");
        out.push_str("================================\n\n");

        if self.devices.is_empty() {
            out.push_str("No audio output devices detected.\n");
            return out;
        }

        for (idx, dev) in self.devices.iter().enumerate() {
            let default_str = if dev.is_default { "YES" } else { "NO" };
            let id_str = dev.id.as_deref().unwrap_or("[no identifier available]");

            out.push_str(&format!("[{idx}] {}\n", dev.name));
            out.push_str(&format!("    Default : {default_str}\n"));
            out.push_str(&format!("    ID      : {id_str}\n"));

            if let Some(meta) = &dev.metadata {
                if let Some(drv) = &meta.driver {
                    out.push_str(&format!("    Driver  : {drv}\n"));
                }
            }

            if verbose {
                out.push_str("\n    Default Configuration\n");
                out.push_str("    --------------------------------\n");
                if let Some(cfg) = &dev.default_config {
                    out.push_str(&format!("    Channels       : {}\n", cfg.channels));
                    out.push_str(&format!("    Sample Format  : {}\n", cfg.sample_format));
                    out.push_str(&format!("    Sample Rate    : {} Hz\n", cfg.sample_rate));
                    out.push_str(&format!("    Buffer Size    : {}\n", cfg.buffer_size));
                } else {
                    out.push_str("    [Unavailable]\n");
                }

                out.push_str("\n    Supported Configurations\n");
                out.push_str("    --------------------------------\n");
                if dev.supported_configs.is_empty() {
                    out.push_str("    [No supported configurations reported]\n");
                } else {
                    for (c_idx, range) in dev.supported_configs.iter().enumerate() {
                        out.push_str(&format!("    Configuration {}\n", c_idx + 1));
                        out.push_str(&format!("    Channels       : {}\n", range.channels));
                        out.push_str(&format!("    Format         : {}\n", range.sample_format));
                        out.push_str(&format!(
                            "    Sample Rates   : {}\n",
                            range.sample_rate_display()
                        ));
                        out.push_str(&format!("    Buffer Size    : {}\n\n", range.buffer_size));
                    }
                }
            }

            if !dev.warnings.is_empty() {
                out.push_str("    Warnings:\n");
                for w in &dev.warnings {
                    out.push_str(&format!("      - {w}\n"));
                }
            }

            out.push('\n');
        }

        out.push_str(&format!("Total Output Devices: {}\n", self.devices.len()));
        out
    }

    /// Formats the complete doctor diagnostic report matching Section 7 S2.5.
    #[must_use]
    pub fn format_doctor(&self) -> String {
        let mut out = String::new();
        out.push_str("========================================\n");
        out.push_str("             SONAR AUDIO\n");
        out.push_str("         SYSTEM DIAGNOSTICS\n");
        out.push_str("========================================\n\n");

        out.push_str("SYSTEM\n");
        out.push_str("----------------------------------------\n");
        out.push_str(&format!("Platform          : {}\n", self.platform));
        out.push_str(&format!("Architecture      : {}\n", self.architecture));
        out.push_str(&format!("Audio Backend     : {}\n\n", self.audio_backend));

        out.push_str("HOST INFORMATION\n");
        out.push_str("----------------------------------------\n");
        let default_host_name = self
            .hosts
            .iter()
            .find(|h| h.is_default)
            .map(|h| h.name.as_str())
            .unwrap_or("None");
        out.push_str(&format!("Default Host      : {default_host_name}\n"));
        out.push_str(&format!("Available Hosts   : {}\n", self.hosts.len()));
        for host in &self.hosts {
            out.push_str(&format!(
                "  - [{}] Status: {}\n",
                host.name,
                host.status.display_status()
            ));
        }
        out.push('\n');

        out.push_str("OUTPUT DEVICES\n");
        out.push_str("----------------------------------------\n");
        out.push_str(&format!("Total Devices     : {}\n", self.devices.len()));
        let def_dev_name = self
            .default_device
            .as_ref()
            .map(|d| d.name.as_str())
            .unwrap_or("None detected");
        out.push_str(&format!("Default Device    : {def_dev_name}\n\n"));

        out.push_str("DEVICE CAPABILITIES\n");
        out.push_str("----------------------------------------\n");
        if let Some(def_dev) = &self.default_device {
            out.push_str(&format!("Device            : {}\n", def_dev.name));
            if let Some(cfg) = &def_dev.default_config {
                out.push_str(&format!("Channels          : {}\n", cfg.channels));
                out.push_str(&format!("Sample Formats    : {}\n", cfg.sample_format));
                out.push_str(&format!("Default Rate      : {} Hz\n", cfg.sample_rate));
            } else {
                out.push_str("Channels          : Unknown\n");
                out.push_str("Sample Formats    : Unknown\n");
                out.push_str("Default Rate      : Unknown\n");
            }

            if let Some(range_str) = def_dev.overall_sample_rate_range() {
                out.push_str(&format!("Sample Rate Range : {range_str}\n"));
            } else {
                out.push_str("Sample Rate Range : Unknown\n");
            }
        } else {
            out.push_str("Device            : None available\n");
        }
        out.push('\n');

        out.push_str("DIAGNOSTIC SUMMARY\n");
        out.push_str("----------------------------------------\n");
        let host_status_str = if self
            .hosts
            .iter()
            .any(|h| h.is_default && h.status.is_available())
        {
            "AVAILABLE"
        } else {
            "UNAVAILABLE"
        };
        let output_status_str = if !self.devices.is_empty() {
            "AVAILABLE"
        } else {
            "NO_DEVICES"
        };
        let config_status_str = if self.devices.iter().any(|d| d.default_config.is_some()) {
            "INSPECTED"
        } else {
            "NOT_INSPECTED"
        };

        out.push_str(&format!("Host Status       : {host_status_str}\n"));
        out.push_str(&format!("Output Status     : {output_status_str}\n"));
        out.push_str(&format!("Configuration     : {config_status_str}\n"));
        out.push_str(&format!("Warnings          : {}\n\n", self.warnings.len()));

        if !self.warnings.is_empty() {
            out.push_str("WARNING DETAILS\n");
            out.push_str("----------------------------------------\n");
            for w in &self.warnings {
                out.push_str(&format!("- {w}\n"));
            }
            out.push('\n');
        }

        out.push_str("========================================\n");
        out.push_str("SONAR AUDIO DIAGNOSTICS COMPLETE\n");
        out.push_str("========================================\n");

        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio::config::{
        BufferSizeInfo, SampleFormatInfo, StreamConfigInfo, StreamConfigRangeInfo,
    };
    use crate::audio::host::HostStatus;

    fn mock_report() -> AudioSystemReport {
        let mut dev = AudioDeviceInfo::new("Speakers (Realtek Audio)", true);
        dev.id = Some("{mock-guid}".into());
        dev.default_config = Some(StreamConfigInfo {
            channels: 2,
            sample_rate: 48000,
            sample_format: SampleFormatInfo::F32,
            buffer_size: BufferSizeInfo::BackendDefault,
        });
        dev.supported_configs = vec![StreamConfigRangeInfo {
            channels: 2,
            min_sample_rate: 44100,
            max_sample_rate: 96000,
            sample_format: SampleFormatInfo::F32,
            buffer_size: BufferSizeInfo::BackendDefault,
        }];

        AudioSystemReport {
            platform: "Windows".into(),
            architecture: "x86_64".into(),
            audio_backend: "WASAPI".into(),
            hosts: vec![HostInfo::new("WASAPI", true, HostStatus::Available)],
            devices: vec![dev.clone()],
            default_device: Some(dev),
            warnings: Vec::new(),
        }
    }

    #[test]
    fn test_report_is_healthy() {
        let report = mock_report();
        assert!(report.is_healthy());
    }

    #[test]
    fn test_format_devices_output() {
        let report = mock_report();
        let formatted = report.format_devices(false);
        assert!(formatted.contains("AUDIO OUTPUT DEVICES"));
        assert!(formatted.contains("Speakers (Realtek Audio)"));
        assert!(formatted.contains("Default : YES"));
        assert!(formatted.contains("Total Output Devices: 1"));
    }

    #[test]
    fn test_format_devices_verbose_output() {
        let report = mock_report();
        let formatted = report.format_devices(true);
        assert!(formatted.contains("Default Configuration"));
        assert!(formatted.contains("Channels       : 2"));
        assert!(formatted.contains("Sample Format  : F32"));
        assert!(formatted.contains("Sample Rates   : 44100 - 96000 Hz"));
    }

    #[test]
    fn test_format_doctor_output() {
        let report = mock_report();
        let doctor = report.format_doctor();
        assert!(doctor.contains("SONAR AUDIO"));
        assert!(doctor.contains("SYSTEM DIAGNOSTICS"));
        assert!(doctor.contains("Platform          : Windows"));
        assert!(doctor.contains("Audio Backend     : WASAPI"));
        assert!(doctor.contains("Host Status       : AVAILABLE"));
        assert!(doctor.contains("Sample Rate Range : 44100 - 96000 Hz"));
        assert!(doctor.contains("SONAR AUDIO DIAGNOSTICS COMPLETE"));
    }
}
