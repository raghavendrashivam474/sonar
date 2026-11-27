//! # SONAR — Audio Host Discovery & Management
//!
//! Discovers available platform audio hosts (WASAPI on Windows) and queries default
//! host availability using application-owned data structures.

use super::AudioError;

/// Application-owned representation of an audio host's operational status.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HostStatus {
    /// Host was successfully discovered and initialized.
    Available,
    /// Host was listed as available by CPAL but failed to instantiate.
    Unavailable(String),
}

impl HostStatus {
    /// Returns `true` if the host is available and usable.
    #[must_use]
    pub fn is_available(&self) -> bool {
        matches!(self, Self::Available)
    }

    /// Returns a human-readable display string for CLI output.
    #[must_use]
    pub fn display_status(&self) -> &str {
        match self {
            Self::Available => "AVAILABLE",
            Self::Unavailable(_) => "UNAVAILABLE",
        }
    }
}

/// Application-owned summary of an audio host.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HostInfo {
    /// Backend host identifier name (e.g., "WASAPI", "ASIO", "DirectSound").
    pub name: String,
    /// Whether this host is currently the operating system's default audio backend.
    pub is_default: bool,
    /// Initialization and availability status of the host.
    pub status: HostStatus,
}

impl HostInfo {
    /// Creates a new `HostInfo` instance.
    #[must_use]
    pub fn new(name: impl Into<String>, is_default: bool, status: HostStatus) -> Self {
        Self {
            name: name.into(),
            is_default,
            status,
        }
    }
}

/// Discovers all audio hosts registered on the platform, identifying the default host
/// and verifying initialization status for each host.
#[must_use]
pub fn discover_hosts() -> Vec<HostInfo> {
    let default_host_id = cpal::default_host().id();
    let available_ids = cpal::available_hosts();

    let mut hosts = Vec::with_capacity(available_ids.len());

    for host_id in available_ids {
        let is_default = host_id == default_host_id;
        let host_name = host_id.name().to_string();

        let status = match cpal::host_from_id(host_id) {
            Ok(_) => HostStatus::Available,
            Err(e) => HostStatus::Unavailable(e.to_string()),
        };

        hosts.push(HostInfo::new(host_name, is_default, status));
    }

    hosts
}

/// Retrieves the default host ID name if available.
#[must_use]
pub fn default_host_name() -> String {
    cpal::default_host().id().name().to_string()
}

/// Initializes a CPAL audio host by its identifier, converting failures to `AudioError`.
pub fn init_host(host_id: cpal::HostId) -> Result<cpal::Host, AudioError> {
    cpal::host_from_id(host_id)
        .map_err(|e| AudioError::HostUnavailable(format!("{}: {}", host_id.name(), e)))
}

/// Initializes the default platform CPAL audio host.
#[must_use]
pub fn init_default_host() -> cpal::Host {
    cpal::default_host()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_host_status_helpers() {
        let avail = HostStatus::Available;
        assert!(avail.is_available());
        assert_eq!(avail.display_status(), "AVAILABLE");

        let unavail = HostStatus::Unavailable("Device not ready".into());
        assert!(!unavail.is_available());
        assert_eq!(unavail.display_status(), "UNAVAILABLE");
    }

    #[test]
    fn test_host_info_construction() {
        let host = HostInfo::new("WASAPI", true, HostStatus::Available);
        assert_eq!(host.name, "WASAPI");
        assert!(host.is_default);
        assert_eq!(host.status, HostStatus::Available);
    }

    #[test]
    fn test_discover_hosts_returns_at_least_default_host() {
        let hosts = discover_hosts();
        assert!(
            !hosts.is_empty(),
            "Expected at least one audio host on Windows"
        );
        let default_count = hosts.iter().filter(|h| h.is_default).count();
        assert_eq!(default_count, 1, "Expected exactly one default audio host");

        let def_name = default_host_name();
        let default_host = hosts.iter().find(|h| h.is_default).unwrap();
        assert_eq!(default_host.name, def_name);
        assert!(default_host.status.is_available());
    }

    #[test]
    fn test_init_default_host_succeeds() {
        let host = init_default_host();
        assert_eq!(host.id().name(), default_host_name());
    }
}
