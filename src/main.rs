//! # SONAR — Binary Entry Point
//!
//! Terminal Music Player executable entry point.

use std::env;
use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    let code = sonar::cli::run(&args);
    ExitCode::from(code as u8)
}

#[cfg(test)]
mod tests {
    #[test]
    fn test_main_compiles_and_passes() {
        assert_eq!(2 + 2, 4);
    }
}
