//! # Integration Tests — Audio Device Discovery & Diagnostics

use sonar::audio::config::{
    BufferSizeInfo, SampleFormatInfo, StreamConfigInfo, StreamConfigRangeInfo,
};
use sonar::audio::device::AudioDeviceInfo;
use sonar::audio::host::{HostInfo, HostStatus};
use sonar::cli::commands::CliCommand;
use sonar::diagnostics::report::AudioSystemReport;

#[test]
fn test_cli_parsing_matrix() {
    assert_eq!(
        CliCommand::parse_args(vec!["devices"]).unwrap(),
        CliCommand::Devices { verbose: false }
    );
    assert_eq!(
        CliCommand::parse_args(vec!["devices", "--verbose"]).unwrap(),
        CliCommand::Devices { verbose: true }
    );
    assert_eq!(
        CliCommand::parse_args(vec!["doctor"]).unwrap(),
        CliCommand::Doctor
    );
    assert_eq!(
        CliCommand::parse_args(vec!["--help"]).unwrap(),
        CliCommand::Help
    );
    assert_eq!(
        CliCommand::parse_args(vec!["version"]).unwrap(),
        CliCommand::Version
    );
    assert!(CliCommand::parse_args(vec!["invalid-cmd"]).is_err());
}

#[test]
fn test_empty_devices_report_formatting() {
    let empty_report = AudioSystemReport {
        platform: "Windows".into(),
        architecture: "x86_64".into(),
        audio_backend: "WASAPI".into(),
        hosts: vec![HostInfo::new("WASAPI", true, HostStatus::Available)],
        devices: Vec::new(),
        default_device: None,
        warnings: vec!["No audio output devices detected.".into()],
    };

    assert!(!empty_report.is_healthy());
    let formatted = empty_report.format_devices(false);
    assert!(formatted.contains("No audio output devices detected."));

    let doctor = empty_report.format_doctor();
    assert!(doctor.contains("Total Devices     : 0"));
    assert!(doctor.contains("Default Device    : None detected"));
    assert!(doctor.contains("Output Status     : NO_DEVICES"));
}

#[test]
fn test_report_preserves_multiple_supported_configurations() {
    let mut dev = AudioDeviceInfo::new("Headphones", false);
    dev.default_config = Some(StreamConfigInfo {
        channels: 2,
        sample_rate: 48000,
        sample_format: SampleFormatInfo::F32,
        buffer_size: BufferSizeInfo::BackendDefault,
    });
    dev.supported_configs = vec![
        StreamConfigRangeInfo {
            channels: 2,
            min_sample_rate: 44100,
            max_sample_rate: 96000,
            sample_format: SampleFormatInfo::F32,
            buffer_size: BufferSizeInfo::BackendDefault,
        },
        StreamConfigRangeInfo {
            channels: 2,
            min_sample_rate: 44100,
            max_sample_rate: 48000,
            sample_format: SampleFormatInfo::I16,
            buffer_size: BufferSizeInfo::BackendDefault,
        },
    ];

    let report = AudioSystemReport {
        platform: "Windows".into(),
        architecture: "x86_64".into(),
        audio_backend: "WASAPI".into(),
        hosts: vec![HostInfo::new("WASAPI", true, HostStatus::Available)],
        devices: vec![dev],
        default_device: None,
        warnings: Vec::new(),
    };

    let formatted_verbose = report.format_devices(true);
    assert!(formatted_verbose.contains("Configuration 1"));
    assert!(formatted_verbose.contains("Configuration 2"));
    assert!(formatted_verbose.contains("44100 - 96000 Hz"));
    assert!(formatted_verbose.contains("44100 - 48000 Hz"));
}
