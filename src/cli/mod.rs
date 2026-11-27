//! # SONAR — Command Line Interface
//!
//! Entry point for CLI argument processing and command routing.

pub mod commands;

pub use commands::{execute_command, CliCommand};

/// Runs the CLI application from an argument iterator.
pub fn run<I, T>(args: I) -> i32
where
    I: IntoIterator<Item = T>,
    T: AsRef<str>,
{
    match CliCommand::parse_args(args) {
        Ok(cmd) => execute_command(cmd),
        Err(err) => {
            eprintln!("{err}");
            commands::exit_codes::INVALID_ARGUMENTS
        }
    }
}
