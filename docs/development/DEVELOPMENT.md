# SONAR — Engineering & Development Standards

## 1. Toolchain & Environment

- **Rust Version:** stable (MSVC toolchain on Windows 10/11 x64).
- **Recommended Setup:** Visual Studio Code / RustRover / Neovim with rust-analyzer.

---

## 2. Standard Quality Verification Suite

All code must pass the following verification pipeline with zero warnings or errors prior to committing:

\\\powershell
# 1. Format check
cargo fmt --check

# 2. Strict linter check
cargo clippy --all-targets --all-features -- -D warnings

# 3. Unit and integration tests
cargo test

# 4. Type & compilation check
cargo check

# 5. Release binary build check
cargo build --release
\\\

---

## 3. Code Standards & Best Practices

1. **Prefer Safe Rust:** unsafe blocks are forbidden unless strictly required for low-level OS interop, and must always include a \// SAFETY:\ explanatory comment.
2. **Minimal & Scoped Dependencies:** Every new dependency in Cargo.toml must be evaluated for maintenance, compile cost, and security.
3. **No Dead Code / Suppressed Lints:** Do not blanket-allow lints without documented justification.
4. **Clean Error Handling:** Avoid .unwrap() and .expect() in non-test production code. Propagate errors using the ? operator.
5. **No Monorepo Spillover:** Changes must remain strictly inside sonar/ except for .github/workflows/sonar-ci.yml.