---
id: game-stage-scan-quality
title: Export per-surface scan sharpness and usable bounds in Stage Kit
status: open
priority: 3
area: game
files: [crates/lumap-core/src/game.rs, crates/lumap-app/src/cli.rs, crates/lumap-app/src/editor/scan/surface.rs]
depends: [usable-area-per-surface]
added: 2026-12-10
---
Consume the per-surface focus, room-light brightness, and unclipped border metrics produced by `usable-area-per-surface` when building `StageKit` (`write_stage_kit`), adding optional `sharpness` and `usable_bounds` fields to `StageSurface` in `stage.json` plus a `stage_quality.png` heatmap so games automatically avoid placing legible HUD text or targets inside occluded furniture or soft-focus fringes. Done: Stage Kit export tests and `docs/lab.md` / `games.md` updates.
