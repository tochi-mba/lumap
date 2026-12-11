---
id: game-baked-warp-export
title: Export standalone baked warp shader and blend masks for game engines
status: open
priority: 3
area: game
files: [crates/lumap-core/src/game.rs, crates/lumap-app/src/cli.rs, examples/unity-starter/LumapStage.cs]
depends: []
added: 2026-12-09
---
Add an advanced export option to `StageKit` / `lumap export-stage` that writes per-output homography matrices, Bezier UV displacement maps, and edge-blend alpha PNGs plus a Unity HLSL post-process shader so permanent installations can fullscreen a standalone game build directly on projectors without running lumap in the background. Done: unit tests for warp map generation and Unity shader sample verified.
