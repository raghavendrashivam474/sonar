//! # SONAR — CLI Commands & Dispatch
//!
//! Parses command-line arguments and routes execution to diagnostics,
//! decoding, and real-time playback subsystems without leaking external library types.

use crate::decoder::{inspect_file, open_decoder, AudioDecoder, AudioFileMetadata};
use crate::diagnostics::inspect_audio_system;
use std::path::Path;

/// Documented process exit codes for SONAR CLI invocations.
pub mod exit_codes {
    /// Command completed successfully.
    pub const SUCCESS: i32 = 0;
    /// CLI argument syntax or missing required argument.
    pub const INVALID_ARGUMENTS: i32 = 1;
    /// Fatal error interacting with the OS audio subsystem (S2).
    pub const FATAL_AUDIO_ERROR: i32 = 2;
    /// Audio decoding error, unsupported format, or corrupted file (S3).
    pub const FATAL_DECODER_ERROR: i32 = 3;
    /// Terminal user interface or interactive runtime error (S4).
    pub const FATAL_TUI_ERROR: i32 = 4;
}

/// Parsed command representation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CliCommand {
    /// List output audio devices.
    Devices { verbose: bool },
    /// Run comprehensive audio subsystem diagnostics.
    Doctor,
    /// Inspect audio file container, track properties, and metadata tags.
    Inspect { file_path: String },
    /// Incremental test-decode of an audio file through EOF, reporting stats.
    Decode { file_path: String },
    /// Play an audio file in the interactive terminal music player (S4).
    Play { file_path: String },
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
            "inspect" => {
                if items.len() < 2 || items[1].trim().is_empty() {
                    return Err(
                        "Error: 'inspect' requires a file path.\nUsage: sonar inspect <FILE>"
                            .into(),
                    );
                }
                Ok(Self::Inspect {
                    file_path: items[1].clone(),
                })
            }
            "decode" => {
                if items.len() < 2 || items[1].trim().is_empty() {
                    return Err(
                        "Error: 'decode' requires a file path.\nUsage: sonar decode <FILE>".into(),
                    );
                }
                Ok(Self::Decode {
                    file_path: items[1].clone(),
                })
            }
            "play" => {
                if items.len() < 2 || items[1].trim().is_empty() {
                    return Err(
                        "Error: 'play' requires a file path.\nUsage: sonar play <FILE>".into(),
                    );
                }
                Ok(Self::Play {
                    file_path: items[1].clone(),
                })
            }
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
        CliCommand::Inspect { file_path } => execute_inspect(&file_path),
        CliCommand::Decode { file_path } => execute_decode(&file_path),
        CliCommand::Play { file_path } => execute_play(&file_path),
    }
}

fn execute_inspect(file_path: &str) -> i32 {
    match inspect_file(file_path) {
        Ok(meta) => {
            print!("{}", format_inspection(&meta));
            exit_codes::SUCCESS
        }
        Err(e) => {
            eprintln!("Error inspecting audio file '{file_path}':\n  {e}");
            exit_codes::FATAL_DECODER_ERROR
        }
    }
}

fn execute_decode(file_path: &str) -> i32 {
    let path = Path::new(file_path);
    let mut decoder = match open_decoder(path) {
        Ok(d) => d,
        Err(e) => {
            eprintln!("Error opening decoder for '{file_path}':\n  {e}");
            return exit_codes::FATAL_DECODER_ERROR;
        }
    };

    let sample_rate = decoder.format().sample_rate;
    let channels = decoder.format().channels;
    let codec_name = decoder.metadata().track.codec.to_string();

    let mut total_frames: u64 = 0;
    let mut chunk_count: usize = 0;
    let mut peak_amplitude: f32 = 0.0;
    let mut sum_squared: f64 = 0.0;
    let mut total_samples: u64 = 0;

    loop {
        match decoder.next_chunk() {
            Ok(Some(chunk)) => {
                total_frames = total_frames.saturating_add(chunk.frames as u64);
                chunk_count += 1;

                for &s in &chunk.samples {
                    let abs_s = s.abs();
                    if abs_s > peak_amplitude {
                        peak_amplitude = abs_s;
                    }
                    sum_squared += f64::from(s) * f64::from(s);
                    total_samples += 1;
                }
            }
            Ok(None) => break,
            Err(e) => {
                eprintln!("\nDecoding aborted due to error:\n  {e}");
                return exit_codes::FATAL_DECODER_ERROR;
            }
        }
    }

    let duration_secs = if sample_rate > 0 {
        total_frames as f64 / f64::from(sample_rate)
    } else {
        0.0
    };

    let rms = if total_samples > 0 {
        (sum_squared / total_samples as f64).sqrt() as f32
    } else {
        0.0
    };

    let rms_db = if rms > 0.0 {
        20.0 * rms.log10()
    } else {
        -999.0
    };

    println!("SONAR — Audio Decoding");
    println!("========================================");
    println!("File:            {file_path}");
    println!("Codec:           {codec_name}");
    println!("Sample Rate:     {sample_rate} Hz");
    println!("Channels:        {channels}");
    println!();
    println!("Decoding Summary:");
    println!("  Status:          Complete (EOF reached)");
    println!("  Decoded Frames:  {total_frames}");
    println!("  Chunks:          {chunk_count}");
    println!("  Duration:        {duration_secs:.2} seconds");
    println!();
    println!("Audio Statistics:");
    println!("  Peak Amplitude:  {peak_amplitude:.4}");
    if rms_db < -900.0 {
        println!("  RMS Level:       -inf dBFS");
    } else {
        println!("  RMS Level:       {rms_db:.2} dBFS");
    }
    println!();
    println!("PCM Representation:");
    println!("  Format:          F32 Interleaved");
    println!("  Channels:        {channels}");
    println!("========================================");
    println!("Result: Decoding successful.");

    exit_codes::SUCCESS
}

#[cfg(feature = "tui")]
fn execute_play(file_path: &str) -> i32 {
    use crate::playback::PlaybackController;
    use crate::tui::run_app;
    use crate::visualization::SpectrumAnalyzer;
    let (analyzer, viz_tx) = SpectrumAnalyzer::spawn();
    let mut controller = PlaybackController::new(0.8);
    controller.set_analysis_sender(viz_tx);

    let path = Path::new(file_path);
    if let Err(e) = controller.load_file(path) {
        eprintln!("Error loading audio file '{file_path}':\n  {e}");
        return exit_codes::FATAL_DECODER_ERROR;
    }

    if let Err(e) = controller.play() {
        eprintln!("Error starting playback for '{file_path}':\n  {e}");
        return exit_codes::FATAL_AUDIO_ERROR;
    }

    if let Err(e) = run_app(controller, analyzer.state) {
        eprintln!("Terminal UI error: {e}");
        return exit_codes::FATAL_TUI_ERROR;
    }

    exit_codes::SUCCESS
}

/// Fallback for builds without the `tui` feature: the interactive terminal
/// UI is not compiled in, so `sonar play` cannot start.
#[cfg(not(feature = "tui"))]
fn execute_play(file_path: &str) -> i32 {
    eprintln!("Error: 'play' requires the terminal UI, which is not compiled into this build.");
    eprintln!("File: {file_path}");
    eprintln!(
        "Rebuild with the `tui` Cargo feature (or the default features) to enable `sonar play`."
    );
    exit_codes::FATAL_TUI_ERROR
}

fn format_inspection(meta: &AudioFileMetadata) -> String {
    let mut out = String::new();
    out.push_str("SONAR — Audio File Inspection\n");
    out.push_str("========================================\n");
    out.push_str(&format!("File:         {}\n", meta.file_path));
    out.push_str(&format!("Container:    {}\n", meta.container));
    out.push_str(&format!("Codec:        {}\n", meta.track.codec));
    out.push_str(&format!(
        "Track:        Audio Track {}\n",
        meta.track.track_index + 1
    ));
    out.push('\n');
    out.push_str("Audio Stream:\n");
    out.push_str(&format!("  Sample Rate:   {} Hz\n", meta.track.sample_rate));
    out.push_str(&format!("  Channels:      {}\n", meta.track.channels));
    if let Some(layout) = &meta.track.channel_layout {
        out.push_str(&format!("  Layout:        {layout}\n"));
    }
    if let Some(bits) = meta.track.bit_depth {
        out.push_str(&format!("  Bit Depth:     {bits}-bit\n"));
    }
    if let Some(dur) = meta.duration_seconds {
        out.push_str(&format!("  Duration:      {dur:.2} seconds\n"));
    }
    if let Some(frames) = meta.total_frames {
        out.push_str(&format!("  Total Frames:  {frames}\n"));
    }
    out.push('\n');

    let has_tags =
        meta.tags.title.is_some() || meta.tags.artist.is_some() || meta.tags.album.is_some();
    if has_tags {
        out.push_str("Metadata Tags:\n");
        if let Some(title) = &meta.tags.title {
            out.push_str(&format!("  Title:         {title}\n"));
        }
        if let Some(artist) = &meta.tags.artist {
            out.push_str(&format!("  Artist:        {artist}\n"));
        }
        if let Some(album) = &meta.tags.album {
            out.push_str(&format!("  Album:         {album}\n"));
        }
        out.push('\n');
    }

    out.push_str("Status: Supported\n");
    out.push_str("========================================\n");
    out
}

/// Prints CLI usage summary.
pub fn print_usage() {
    println!("{}", crate::banner());
    println!();
    println!("USAGE:");
    println!("    sonar <COMMAND> [OPTIONS]");
    println!();
    println!("COMMANDS:");
    println!("    play <FILE>           Play audio file in interactive terminal UI");
    println!("    devices               List available audio output devices");
    println!(
        "    devices --verbose     Inspect technical capabilities and supported configurations"
    );
    println!("    doctor                Run comprehensive audio subsystem diagnostics");
    println!("    inspect <FILE>        Inspect audio container, codec, track info, and tags");
    println!("    decode <FILE>         Decode audio incrementally to verify PCM stream and stats");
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
    fn test_parse_inspect_valid_and_missing_arg() {
        let args = vec!["inspect", "music/song.flac"];
        let cmd = CliCommand::parse_args(args).unwrap();
        assert_eq!(
            cmd,
            CliCommand::Inspect {
                file_path: "music/song.flac".into(),
            }
        );

        let missing = vec!["inspect"];
        assert!(CliCommand::parse_args(missing).is_err());
    }

    #[test]
    fn test_parse_decode_valid_and_missing_arg() {
        let args = vec!["decode", "music/song.mp3"];
        let cmd = CliCommand::parse_args(args).unwrap();
        assert_eq!(
            cmd,
            CliCommand::Decode {
                file_path: "music/song.mp3".into(),
            }
        );

        let missing = vec!["decode"];
        assert!(CliCommand::parse_args(missing).is_err());
    }

    #[test]
    fn test_parse_play_valid_and_missing_arg() {
        let args = vec!["play", "music/song.flac"];
        let cmd = CliCommand::parse_args(args).unwrap();
        assert_eq!(
            cmd,
            CliCommand::Play {
                file_path: "music/song.flac".into(),
            }
        );

        let missing = vec!["play"];
        assert!(CliCommand::parse_args(missing).is_err());
    }

    #[test]
    fn test_parse_unknown_argument_returns_error() {
        let args = vec!["frobnicate", "track.mp3"];
        let res = CliCommand::parse_args(args);
        assert!(res.is_err());
        assert!(res
            .unwrap_err()
            .contains("Unknown command or option: 'frobnicate'"));
    }
}
