---
id: overhaul-p1-file-splits-lint-hygiene
title: Split >950-line files, remove blanket clippy allows, and enforce platform isolation
status: open
priority: 1
area: arch
files: [crates/lumap-app/src/editor/mod.rs, crates/lumap-app/src/editor/camera.rs, crates/lumap-app/src/editor/live_camera.rs, crates/lumap-vision/src/lib.rs, crates/lumap-render/src/gpu.rs, xtask/src/main.rs]
depends: [overhaul-p1-headless-session-crate]
added: 2026-12-12
---
Eliminate file-length pressure points, restore Clippy enforcement across 100k LOC, and enforce platform isolation.

What & Why:
- 7 files sit at 980-999 lines (`state/mod.rs` 999, `camera.rs` 997, `state/companion.rs` 996, `gpu.rs` 995, `lab/routes.rs` 993, `live_camera.rs` 986, `project/tests.rs` 981) and 18 more at 900-979 lines, constantly risking `xtask file-lengths` failure.
- `editor/mod.rs:2-9`, `lumap-vision/src/lib.rs:6`, and `camera/mod.rs:2` suppress `dead_code`, `clippy::pedantic`, `clippy::unwrap_used`, and `missing_docs` across ~100k LOC.
- `cfg(windows|target_os|unix)` leaks into `frame.rs:911`, `companion_view.rs:72`, `update/worker.rs:44`, `web/mod.rs:566`, and top-level `spout.rs` outside `CLAUDE.md`'s approved modules.

Changes:
1. Split all files over 850 lines into focused submodules under ~600 lines.
2. Remove blanket `#![allow(...)]` pragmas cleanly and fix surfaced pedantic/dead-code/doc warnings.
3. Move scattered OS-specific helpers into `lumap-sources::live_input` (and approved OS boundary), and add `cargo xtask check-platforms-isolation` + extend `long_files` to check `.js`, `.css`, `.py`, `.ps1`, `.iss`, and `.json`.

Done looks like:
- `xtask file-lengths`, `xtask check-platforms-isolation`, strict `cargo doc --all-features`, and `cargo clippy --workspace --all-targets --all-features -- -D warnings` pass cleanly with no blanket allows.
