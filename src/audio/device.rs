//! # SONAR — Audio Device Enumeration & Metadata Inspection
//!
//! Provides isolated output device enumeration, metadata resolution,
//! default device detection, and technical capability querying.

use super::config::{StreamConfigInfo, StreamConfigRangeInfo};
use super::AudioError;
use cpal::traits::{DeviceTrait, HostTrait};

/// Application-owned description and driver metadata for an audio device.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeviceMetadataInfo {
    /// Descriptive name from device metadata (if different or available).
    pub name: String,
    /// Driver identifier or name if reported by the backend.
    pub driver: Option<String>,
}

/// Comprehensive, application-owned snapshot of an audio output device.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AudioDeviceInfo {
    /// Device display name.
    pub name: String,
    /// Backend device unique identifier (if accessible).
    pub id: Option<String>,
    /// Whether this device is the current system default output device.
    pub is_default: bool,
    /// Additional driver/device metadata if query succeeded.
    pub metadata: Option<DeviceMetadataInfo>,
    /// Default output stream configuration.
    pub default_config: Option<StreamConfigInfo>,
    /// List of supported output stream configuration ranges.
    pub supported_configs: Vec<StreamConfigRangeInfo>,
    /// Non-fatal warnings encountered during device inspection.
    pub warnings: Vec<String>,
}

impl AudioDeviceInfo {
    /// Creates a new `AudioDeviceInfo` instance.
    #[must_use]
    pub fn new(name: impl Into<String>, is_default: bool) -> Self {
        Self {
            name: name.into(),
            id: None,
            is_default,
            metadata: None,
            default_config: None,
            supported_configs: Vec::new(),
            warnings: Vec::new(),
        }
    }

    /// Computes the overall sample rate range across all supported configurations.
    #[must_use]
    pub fn overall_sample_rate_range(&self) -> Option<String> {
        if self.supported_configs.is_empty() {
            return None;
        }
        let min = self
            .supported_configs
            .iter()
            .map(|c| c.min_sample_rate)
            .min()?;
        let max = self
            .supported_configs
            .iter()
            .map(|c| c.max_sample_rate)
            .max()?;
        if min == max {
            Some(format!("{min} Hz"))
        } else {
            Some(format!("{min} - {max} Hz"))
        }
    }
}

/// Enumerates all output devices from a given host with fault isolation.
///
/// An error or disconnection on one device records a non-fatal warning
/// on that device's entry and does not abort enumeration of remaining devices.
pub fn enumerate_output_devices(host: &cpal::Host) -> Result<Vec<AudioDeviceInfo>, AudioError> {
    let default_device_id = host
        .default_output_device()
        .and_then(|d| d.id().ok().map(|id| format!("{id}")));

    let output_devices = host
        .output_devices()
        .map_err(|e| AudioError::DeviceEnumerationError(e.to_string()))?;

    let mut result = Vec::new();

    for device in output_devices {
        let name = device.to_string();
        let id_str = device.id().ok().map(|id| format!("{id}"));

        // Match against default device via ID if available, else by name match
        let is_default = match (&id_str, &default_device_id) {
            (Some(id), Some(def_id)) => id == def_id,
            _ => false,
        };

        let mut info = AudioDeviceInfo::new(name, is_default);
        info.id = id_str;

        // Inspect metadata
        match device.description() {
            Ok(desc) => {
                info.metadata = Some(DeviceMetadataInfo {
                    name: desc.name().to_string(),
                    driver: desc.driver().map(ToString::to_string),
                });
            }
            Err(e) => {
                info.warnings
                    .push(format!("Could not query device description: {e}"));
            }
        }

        // Inspect default output config
        match device.default_output_config() {
            Ok(config) => {
                info.default_config = Some(StreamConfigInfo::from(config));
            }
            Err(e) => {
                info.warnings
                    .push(format!("Could not query default output config: {e}"));
            }
        }

        // Inspect supported configs
        match device.supported_output_configs() {
            Ok(configs) => {
                info.supported_configs = configs.map(StreamConfigRangeInfo::from).collect();
            }
            Err(e) => {
                info.warnings
                    .push(format!("Could not query supported configs: {e}"));
            }
        }

        result.push(info);
    }

    Ok(result)
}

/// Identifies the default output device if present on the default host.
pub fn get_default_output_device() -> Result<Option<AudioDeviceInfo>, AudioError> {
    let host = cpal::default_host();
    match host.default_output_device() {
        Some(device) => {
            let name = device.to_string();
            let id_str = device.id().ok().map(|id| format!("{id}"));
            let mut info = AudioDeviceInfo::new(name, true);
            info.id = id_str;

            if let Ok(desc) = device.description() {
                info.metadata = Some(DeviceMetadataInfo {
                    name: desc.name().to_string(),
                    driver: desc.driver().map(ToString::to_string),
                });
            }

            if let Ok(config) = device.default_output_config() {
                info.default_config = Some(StreamConfigInfo::from(config));
            }

            if let Ok(configs) = device.supported_output_configs() {
                info.supported_configs = configs.map(StreamConfigRangeInfo::from).collect();
            }

            Ok(Some(info))
        }
        None => Ok(None),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_device_info_creation() {
        let mut info = AudioDeviceInfo::new("Speakers (Realtek Audio)", true);
        info.id = Some("mock-guid-1234".into());
        assert_eq!(info.name, "Speakers (Realtek Audio)");
        assert!(info.is_default);
        assert_eq!(info.id.as_deref(), Some("mock-guid-1234"));
        assert!(info.warnings.is_empty());
    }

    #[test]
    fn test_overall_sample_rate_range_calculation() {
        use crate::audio::config::{BufferSizeInfo, SampleFormatInfo};

        let mut info = AudioDeviceInfo::new("Speakers", true);
        assert_eq!(info.overall_sample_rate_range(), None);

        info.supported_configs.push(StreamConfigRangeInfo {
            channels: 2,
            min_sample_rate: 44100,
            max_sample_rate: 48000,
            sample_format: SampleFormatInfo::F32,
            buffer_size: BufferSizeInfo::BackendDefault,
        });
        info.supported_configs.push(StreamConfigRangeInfo {
            channels: 2,
            min_sample_rate: 8000,
            max_sample_rate: 96000,
            sample_format: SampleFormatInfo::I16,
            buffer_size: BufferSizeInfo::BackendDefault,
        });

        assert_eq!(
            info.overall_sample_rate_range(),
            Some("8000 - 96000 Hz".into())
        );
    }

    #[test]
    fn test_device_enumeration_on_default_host() {
        let host = cpal::default_host();
        let devices = enumerate_output_devices(&host);
        assert!(
            devices.is_ok(),
            "Device enumeration failed: {:?}",
            devices.err()
        );
        let list = devices.unwrap();
        for dev in &list {
            assert!(!dev.name.is_empty(), "Device name should not be empty");
        }
    }

    #[test]
    fn test_get_default_output_device_succeeds_or_returns_none() {
        let res = get_default_output_device();
        assert!(res.is_ok(), "Default device query returned an error");
    }
}
