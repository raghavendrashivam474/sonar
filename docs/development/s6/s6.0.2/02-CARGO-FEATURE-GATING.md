# S6.0.2 — Work Package 02 Deliverable: Cargo Feature Gating

**Date:** 2026-11-28  
**Work Package:** WP-02 — Cargo Feature Gating  
**Status:** COMPLETE & VERIFIED  

# Feature Architecture & Dependency Graph

`Cargo.toml` now defines explicit feature flags decoupling presentation/terminal dependencies from core audio capabilities:

```toml
[features]
default = ["cli", "tui"]
cli = []
tui = ["cli", "dep:ratatui", "dep:crossterm"]
flutter = []
```

## Dependency Isolation Matrix

| Subsystem / Target | Dependencies Included | Dependencies Excluded |
| :--- | :--- | :--- |
| Default (`cli` + `tui`) | `cpal`, `symphonia`, `ratatui`, `crossterm` | None |
| CLI Only (`--features cli`) | `cpal`, `symphonia` | `ratatui`, `crossterm` |
| Headless Library (`--no-default-features`) | `cpal`, `symphonia` | `ratatui`, `crossterm` |
| Flutter Surface (`--features flutter`) | `cpal`, `symphonia` | `ratatui`, `crossterm` |

---

## 2. Source Code Gating

### `src/lib.rs`

```rust
#[cfg(feature = "cli")]
pub mod cli;

#[cfg(feature = "tui")]
pub mod tui;
```

Unconditional core modules: `audio`, `decoder`, `diagnostics`, `output`, `pipeline`, `playback`, `visualization`.

### `src/cli/commands.rs`

* When `tui` is enabled: `execute_play()` runs `run_app()` with Ratatui and Crossterm.
* When `tui` is disabled (`#[cfg(not(feature = "tui"))]`): `execute_play()` prints an informative error explaining that the terminal UI was not compiled into this build, returning `exit_codes::FATAL_TUI_ERROR`.
* `CliCommand::Play` parsing is preserved across all combinations, maintaining test compatibility.

### `Cargo.toml` Binary & Test Declarations

* `[[bin]]` has `required-features = ["cli"]`, preventing binary compilation failures in library-only configurations.
* `[[test]]` name `"diagnostics_tests"` has `required-features = ["cli"]`, cleanly gating CLI integration tests.

---

## 3. Empirical Verification Matrix

| Configuration | Command | Compile Result | Test Result |
| :--- | :--- | :--- | :--- |
| Default | `cargo test` | PASS | 82/82 PASS (100% baseline preserved) |
| Headless Lib | `cargo test --no-default-features --lib` | PASS | 54/54 PASS (core engine only) |
| CLI Only | `cargo test --no-default-features --features cli` | PASS | 81/81 PASS (TUI test cleanly skipped) |
| Flutter Lib | `cargo check --no-default-features --features flutter --lib` | PASS | PASS |
| Linter | `cargo clippy --all-targets --all-features -- -D warnings` | PASS | 0 warnings |
| Formatter | `cargo fmt --check` | PASS | 0 diffs |