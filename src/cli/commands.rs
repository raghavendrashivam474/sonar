//! # SONAR — CLI Commands & Dispatch
//!
//! Parses command-line arguments and routes execution to the diagnostics subsystem.

use crate::diagnostics::inspect_audio_system;

/// Documented process exit codes for SONAR CLI invocations.
pub mod exit_codes {
    pub const SUCCESS: i32 = 0;
    pub const INVALID_ARGUMENTS: i32 = 1;
    pub const FATAL_AUDIO_ERROR: i32 = 2;
}

/// Parsed command representation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CliCommand {
    /// List output audio devices.
    Devices { verbose: bool },
    /// Run comprehensive audio subsystem diagnostics.
    Doctor,
    /// Display help/usage information.
    Help,
    /// Display application version banner.
    Version,
}

impl CliCommand {
    /// Parses an iterator of CLI arguments (excluding argv[0]).
    pub fn parse_args<I, T>(args: I) -> Result<Self, String>
    where
        I: IntoIterator<Item = T>,
        T: AsRef<str>,
    {
        let items: Vec<String> = args.into_iter().map(|s| s.as_ref().to_string()).collect();

        if items.is_empty() {
            return Ok(Self::Help);
        }

        match items[0].as_str() {
            "devices" => {
                let verbose = items
                    .iter()
                    .skip(1)
                    .any(|arg| arg == "--verbose" || arg == "-v");
                Ok(Self::Devices { verbose })
            }
            "doctor" => Ok(Self::Doctor),
            "--help" | "-h" | "help" => Ok(Self::Help),
            "--version" | "-V" | "version" => Ok(Self::Version),
            unknown => Err(format!(
                "Unknown command or option: '{unknown}'\nRun 'sonar --help' for usage."
            )),
        }
    }
}

/// Dispatches the parsed command and prints formatted results to stdout.
pub fn execute_command(cmd: CliCommand) -> i32 {
    match cmd {
        CliCommand::Version => {
            println!("{}", crate::banner());
            exit_codes::SUCCESS
        }
        CliCommand::Help => {
            print_usage();
            exit_codes::SUCCESS
        }
        CliCommand::Devices { verbose } => match inspect_audio_system() {
            Ok(report) => {
                print!("{}", report.format_devices(verbose));
                exit_codes::SUCCESS
            }
            Err(e) => {
                eprintln!("Error discovering audio devices: {e}");
                exit_codes::FATAL_AUDIO_ERROR
            }
        },
        CliCommand::Doctor => match inspect_audio_system() {
            Ok(report) => {
                print!("{}", report.format_doctor());
                exit_codes::SUCCESS
            }
            Err(e) => {
                eprintln!("Fatal error during audio diagnostics: {e}");
                exit_codes::FATAL_AUDIO_ERROR
            }
        },
    }
}

/// Prints CLI usage summary.
pub fn print_usage() {
    println!("{}", crate::banner());
    println!();
    println!("USAGE:");
    println!("    sonar <COMMAND> [OPTIONS]");
    println!();
    println!("COMMANDS:");
    println!("    devices               List available audio output devices");
    println!(
        "    devices --verbose     Inspect technical capabilities and supported configurations"
    );
    println!("    doctor                Run comprehensive audio subsystem diagnostics");
    println!("    help, --help, -h      Print help information");
    println!("    version, --version    Print version and sprint banner");
    println!();
    println!("OPTIONS:");
    println!("    -v, --verbose         Provide detailed technical output");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_empty_defaults_to_help() {
        let args: Vec<&str> = vec![];
        let cmd = CliCommand::parse_args(args).unwrap();
        assert_eq!(cmd, CliCommand::Help);
    }

    #[test]
    fn test_parse_devices_standard() {
        let args = vec!["devices"];
        let cmd = CliCommand::parse_args(args).unwrap();
        assert_eq!(cmd, CliCommand::Devices { verbose: false });
    }

    #[test]
    fn test_parse_devices_verbose() {
        let args = vec!["devices", "--verbose"];
        let cmd = CliCommand::parse_args(args).unwrap();
        assert_eq!(cmd, CliCommand::Devices { verbose: true });

        let short_args = vec!["devices", "-v"];
        let short_cmd = CliCommand::parse_args(short_args).unwrap();
        assert_eq!(short_cmd, CliCommand::Devices { verbose: true });
    }

    #[test]
    fn test_parse_doctor() {
        let args = vec!["doctor"];
        let cmd = CliCommand::parse_args(args).unwrap();
        assert_eq!(cmd, CliCommand::Doctor);
    }

    #[test]
    fn test_parse_unknown_argument_returns_error() {
        let args = vec!["play", "track.mp3"];
        let res = CliCommand::parse_args(args);
        assert!(res.is_err());
        assert!(res
            .unwrap_err()
            .contains("Unknown command or option: 'play'"));
    }
}
