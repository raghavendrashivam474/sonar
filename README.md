# SONAR

**A performance-oriented, keyboard-driven terminal music player.**

SONAR is engineered in Rust for modern platforms, prioritizing low latency, minimal resource utilization, pristine audio playback, and responsive terminal-based spectral visualizations.

---

## Current Status: Sprint S2 (Audio Device Discovery & Diagnostics)

Sprint S2 is complete. SONAR features a complete audio subsystem discovery and diagnostic inspection layer powered by CPAL over Windows WASAPI.

### Supported Commands

- `sonar devices`: List all discovered audio output endpoints and identify the system default device.
- `sonar devices --verbose`: Full technical capability inspection (sample formats, rates from 8 kHz to 384 kHz, and buffer sizes).
- `sonar doctor`: Audio subsystem diagnostic health check and host status report.
========================================
SONAR AUDIO
SYSTEM DIAGNOSTICS
SYSTEM
Platform : windows
Architecture : x86_64
Audio Backend : WASAPI

HOST INFORMATION
Default Host : WASAPI
Available Hosts : 1

[WASAPI] Status: AVAILABLE
OUTPUT DEVICES
Total Devices : 2
Default Device : Headphones (Mivi DuoPods i7)

DEVICE CAPABILITIES
Device : Headphones (Mivi DuoPods i7)
Channels : 2
Sample Formats : F32
Default Rate : 48000 Hz
Sample Rate Range : 8000 - 384000 Hz

DIAGNOSTIC SUMMARY
Host Status : AVAILABLE
Output Status : AVAILABLE
Configuration : INSPECTED
Warnings : 0
SONAR AUDIO DIAGNOSTICS COMPLETE
text


---

## Building and Verification

### Prerequisites
- Modern Rust stable toolchain (MSVC on Windows x64).

### Build Commands
```powershell
# Build debug binary
cargo build

# Run unit and integration tests
cargo test --all-targets

# Run linter and format check
cargo clippy --all-targets --all-features -- -D warnings
cargo fmt --check

# Build and run optimized release CLI
cargo run --release -- doctor
cargo run --release -- devices --verbose
Architecture
src/audio/: CPAL host discovery, output device enumeration, and technical stream configuration inspection.
src/diagnostics/: Isolated health assessment and report formatting.
src/cli/: Clean CLI dispatch and documented process exit codes.
See docs/architecture/ARCHITECTURE.md and docs/decisions/ for complete design specifications.

License
This project is licensed under the MIT License.