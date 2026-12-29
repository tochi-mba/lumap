---
updated: 2026-12-29
related: [build-on-lumap.md, ../reference/cli.md]
---
# Building lumap from source

Get lumap building, tested, and checked locally in about 15 minutes.

## Prerequisites

1. **Rust** (stable, edition 2021): install from `https://rustup.rs/`.
2. **Platform C/C++ build tools**:
   - **Windows**: Visual Studio Build Tools with the *Desktop development with C++* workload (`vcvars64.bat`).
   - **macOS**: Xcode Command Line Tools (`xcode-select --install`).
   - **Linux**: `build-essential`, `pkg-config`, and ALSA / graphics / window development libraries used by `wgpu` and `winit`.
3. **Python 3**: used by `cargo xtask ci` for site, documentation, and task list checks.

Optional tools used by extra checks in `cargo xtask ci`:

- **Node.js** (`https://nodejs.org/`): runs site JavaScript and phone remote tests.
- **cargo-deny** (`cargo install cargo-deny --locked`): checks dependency licences and advisories.
- **cargo-nextest** (`cargo install cargo-nextest --locked`): runs tests faster in parallel.
- **cargo-llvm-cov** (`cargo install cargo-llvm-cov --locked`): checks coverage baselines.

## Build and test

On Windows, run commands from a Developer Command Prompt (or after calling `vcvars64.bat`):

```text
cargo build --release -p lumap-app
cargo test -p lumap-core
```

Run the local CI gate:

```text
cargo xtask ci
```

If any optional tool is missing, `cargo xtask ci` prints its name and how to install it.
