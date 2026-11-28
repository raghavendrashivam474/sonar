# S6.0.2 — Work Package 04 Deliverable: Structured Logging & Non-Blocking Diagnostics

**Date:** 2026-11-28  
**Work Package:** WP-04 — Structured Logging  
**Status:** COMPLETE & VERIFIED  

---

## 1. Architectural Strategy & Evaluation

Per the Technology Selection Policy (WP-01.4), logging mechanisms were evaluated across real-time safety, binary overhead, portability, and multi-surface integration:
- **Selected Mechanism:** Rust standard `log` facade (`version = "0.4"`).
- **Justification:** Zero-cost when inactive, zero heap allocations on macro invocation, zero-dependency lightweight integration compatible with Windows WASAPI, Linux, macOS, Android (`android_logger`), and Flutter debug sinks without forcing heavy asynchronous runtimes like `tokio` or complex subscriber graphs.

---

## 2. Refactored Diagnostic Sites

The two direct engine diagnostic output sites identified during Sprint S6.0.1 audit have been replaced:

| Location | Original Code | Refactored Structured Diagnostic | Execution Context |
|---|---|---|---|
| `src/output/stream.rs:136` | `eprintln!("SONAR Audio Stream Error: {err}");` | `log::error!(target: "sonar::audio", "Audio output stream error: {err}");` | CPAL Stream Error Callback |
| `src/playback/worker.rs:107` | `eprintln!("Decoder error in worker thread: {e}");` | `log::error!(target: "sonar::decoder", "Decoder worker error: {e}");` | Decoder Worker Thread |

*Note: The CLI-level `eprintln!` calls in `src/cli/commands.rs` and `src/cli/mod.rs` represent intended user-facing terminal CLI formatting and error exit code reporting and remain preserved.*

---

## 3. Surface Initialization Blueprint

- **CLI / TUI Surface:** When running from terminal, if structured logging output is desired for diagnostics, developers can initialize `env_logger` or `simple_logger` via standard `RUST_LOG=debug sonar ...`.
- **Flutter / Desktop Surface (Planned S6.5):** Initializes a custom log subscriber funneling `sonar::*` log events across the bridge into Dart logger / devtools.
- **Android Surface (Planned S6.6):** Initializes `android_logger` routing all engine logs directly into Android `Logcat` tagged by target (`sonar::audio`, `sonar::decoder`).

---

## 4. Verification

- All 85 unit and integration tests passing.
- 0 compiler warnings, 0 clippy warnings (`-D warnings` enforced).
