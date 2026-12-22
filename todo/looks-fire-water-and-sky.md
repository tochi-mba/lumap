---
id: looks-fire-water-and-sky
title: Candlelight has a wick and wax, so it is a candle and not a glow
status: open
priority: 2
area: looks
files: [crates/lumap-sources/src/generator/hearth.rs, crates/lumap-sources/src/generator/hearth/candle.rs, crates/lumap-sources/src/generator/nature.rs]
depends: []
added: 2026-12-22
---
From the Looks audit of 2026-12-22 (2 of 5). It named five looks; the other four are now `looks-campfire-with-tongues-and-sparks`, `looks-northern-lights-with-rays`, `looks-rain-on-glass-with-drops` and `looks-cherry-blossoms-from-a-branch`.

"Candlelight" (`GeneratorKind::Candle`): give it a wick and wax, so it is a candle and not a glow. It is written, in `crates/lumap-sources/src/generator/hearth/candle.rs`; what is left is to build it, run its tests and look at it.

- A person notices only that the look is better; nothing new is pressed. The name on the tile, the category, the settings and the OSC addresses stay as they are, and a show saved before opens with the same look, drawn better: say so in the `CHANGELOG.md` line.
- The tile's picture is the Library's own moving preview, so it follows the new drawing. Run `render_look_previews`, look at the candle's sheet, and commit the image.
- `generator_costs` (ignored, `generator/mod.rs`) in release before and after, 8 ms a frame at most.

Done looks like: the candle has a dark wick inside its flame and wax under it, on a surface of any shape; no point of it rises more than three times a second at any speed with any music; the sheet looked at and committed; `water_fire_and_sky_are_black_where_nothing_burns_or_shines` in `wall_tests.rs` still holds.

## Docs & ADRs to update

- `docs/design/looks.md` (Candlelight's line), then `cargo xtask docs`; `CHANGELOG.md`. ADR: none expected.

Note (2026-12-22, worktree-agent-a75e9cb02ad8527cd): Written 2026-12-22, not built or run: see docs/plans/untested/looks-fire-water-and-sky.md
