---
id: overhaul-p1-headless-session-crate
title: Extract headless lumap-session crate and decouple lumap-render from vision/toml
status: open
priority: 1
area: arch
files: [Cargo.toml, crates/lumap-render/Cargo.toml, crates/lumap-render/src/room.rs, crates/lumap-app/src/editor/mod.rs, crates/lumap-app/src/editor/record/card_film.rs, crates/lumap-app/src/editor/record/cut_music.rs, crates/lumap-app/src/editor/scan/walkaround.rs]
depends: [overhaul-p1-undo-reconcile-schema]
added: 2026-12-12
---
Rebalance workspace crate boundaries so UI crates never own domain logic and render never depends on vision/toml.

What & Why:
- `lumap-app` holds 91,288 LOC (50.7% of the workspace), including ~35,000+ LOC across 88 non-UI modules (`card_film`, `cut_music`, `walkaround`, `showmaker`, `ambient_sound`, `jukebox`, `game_sfx`, `record/*`, `camera/*`, `scan/*`, `editor/state/*`, `lab/*`, `assistant*`, `update/*`, `settings`).
- `lumap-render` currently depends on `lumap-vision` and `toml` (`crates/lumap-render/Cargo.toml:15-16`) because `lumap-render/src/room.rs` parses `scan.toml` and invokes vision helpers directly.

Changes:
1. Add workspace crate `lumap-session` (zero `egui`/`eframe`/`winit`/`rfd` dependencies) owning `Editor`, `StageArbiter`, `CommandBus`, `LabCore`, `AgentLoop`, `ScanSession`, `Updater`, and `Settings`.
2. Relocate headless media/audio/actioncam-card/ffmpeg-cut/recording/camera modules into `lumap-sources`, headless vision/walkaround/scan-data/square modules into `lumap-vision`, and pure scoring/cut-planning + lightweight `BlurField`/`RoomOptics`/`ScanMesh` data structs into `lumap-core`.
3. Remove `lumap-vision` and `toml` dependencies from `lumap-render` (pass pre-built `ScanMesh`/`BlurField` from `lumap-session` / `lumap-vision`).

Done looks like:
- `cargo tree -p lumap-session` contains zero UI crates; `cargo tree -p lumap-render` contains zero `lumap-vision` or `toml`; all workspace unit/CLI/render tests pass.
