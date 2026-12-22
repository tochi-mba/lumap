# A fine grid drawn through the scan (rig-a-fine-grid-shows-how-true-the-scan-is)

Written 2026-12-22 by reading. Not built, not run, no test run. Site docs not regenerated: run
`cargo xtask docs`.

The grid is worked out on the processor as one still picture in the projector's own pixels and goes
up where the other Set up patterns do (`Editor::enter_tool_stage`, `scan_pattern`). The renderer, its
oracle and the shaders are not touched. Each projector pixel asks the scan which camera pixel sees it,
and the flat wall fitted to the whole scan where that camera pixel belongs; a line is drawn at the
pixels that belong on it.

## Files changed

- `crates/lumap-session/src/scan/fine_grid.rs` (new), one line in `scan/mod.rs`: the picture, and why
  there is none (no scan, being read, unusable, another size, no flat wall).
- `crates/lumap-session/src/state/tool_stage.rs`: `ToolKind::FineGrid`. It comes off by itself when the
  projector's scan is replaced or taken back.
- `crates/lumap-app/src/editor/panels/steps/fine_grid_ui.rs` (new), one line in `steps/mod.rs`: the tile.
  `content.rs`, `content_drop.rs`, `content_previews.rs`, `library_list.rs`, `tile_drop.rs`: it is in
  the Set up group and in `Ctrl+K`, and is not taken by a surface it is dropped on.
- `docs/rig/test-patterns.md`, `docs/rig/scan-details.md`, `docs/design/library.md`, `CHANGELOG.md`, the
  try-out sheet `tryout/a-fine-grid-on-a-flat-wall-stays-straight.md`.

## Tests written

- `cargo nextest run -p lumap-session --all-features -E 'test(/fine_grid/)'`: straight lines through a
  true map, a planted step of 6 pixels, black where nothing was read, no brighter than the *Grid*
  pattern (peak and mean); in the tool stage, the reasons, refused in a live show, up and off, and off
  when the scan is replaced.
- `cargo nextest run -p lumap-app --all-features -E 'test(/the_fine_grid/)'`: the greyed tile with its
  reason and its scan button, then up by its name with no words on the wall, off by *Take it off* and
  by the tile.
- Touched by this: `cargo nextest run -p lumap-app --all-features -E
  'test(/tool_tests|content_tests|content_drop|library/)'` and `cargo nextest run -p lumap-session
  --all-features -E 'test(/tool_stage/)'`

## To check by hand in the app

- Library, *Set up*, without a scan: the tile is grey, the reason shows on hover, and the button under it
  starts the scan. Afterwards *Put it on the wall* puts the grid up.
- With the grid up: `B` makes the wall black and gives the grid back; `Esc` takes it off; going live takes
  it off.
- How long the press takes with a 4K projector: the picture is worked out in one frame, on all cores.
- The tile stands on a row of its own under the other four. It should be as wide as they are.

## To check on the real rig

- The try-out sheet above: straight on a flat wall after a good scan.
- Whether the lines are clean enough to judge when the camera has far fewer pixels than the projector.
  The map between readings is smooth there, but the lines may be ragged by a pixel or two on a good scan.
- Whether lines 1.5 pixels wide are bright enough to see from the seats.

## Least sure of

- That it compiles.
- The lens fitted to the drawn scan `beam_wall`: the tests that use it ask only that lines are there, not
  that they are straight. Straightness is tested on a map made by hand.
- A fault the plane and the lens can follow (the whole scan leaning or stretched) does not show: the grid
  shows waves and steps, not a shift of the whole.
- `Ctrl+K` asks about the first projector with a scan, the press goes to the projector the canvas shows.
  When they differ, the press says why it did not go up.

## Left on the to-do

- Building it, running the tests, and seeing it on a wall.
- "The phone names it": the phone names no Set up pattern today, so nothing was added there.
