---
id: game-rectified-atlas
title: Add optional rectified UV atlas layout mode for skew-free 2D games
status: open
priority: 2
area: game
files: [crates/lumap-core/src/game.rs, crates/lumap-app/src/cli.rs, examples/unity-starter/LumapStage.cs]
depends: []
added: 2026-12-10
---
Add an optional "Rectified atlas" stage layout mode alongside the unified canvas layout in `StageKit` and `Project::with_game`. Packs each non-backdrop calibrated surface into an upright non-overlapping rectangle scaled to its physical `aspect_ratio` with an explicit UV `atlas_rect` in `stage.json`, so 2D UI, menus, and sprite games render completely unskewed while lumap warps each rectangle flush onto angled physical walls. Done: packing unit tests in `lumap-core`, UI toggle, updated `stage_template.png`, and Unity helper support.
