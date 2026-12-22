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

## Second reading

2026-12-22, by a reader who did not write it. Read, not built; no test run. **Verdict: ready to build.**

What was checked against the source:

- **How it goes up.** `Editor::toggle_tool_stage` has one caller outside tests,
  `content::press_tile`. It is reached by the tile, by `Ctrl+K` (`put_found`), and by *Put it on the
  wall*, the offer after a scan started from the tile's own button, which needs its own press
  (`missing_go::go_back_and_do`). Nothing puts it up by itself. OSC, MIDI, cues and the phone cannot
  raise it; `/tool_stage/button back` can only take it off. The lab has no request that names it, but it
  can click the tile as it can click anything. All of this is the same as for *Grid*, except that the
  lab's *ShowPattern* and the Rig's *Test pattern* list have a grid of their own and not this one.
- **How it comes off.** All through `exit_tool_stage`: *Take it off* (`fix_wall`), `Esc`
  (`press_escape`; `shortcuts.rs` on the home page), the second press (`toggle_tool_stage`), a scan
  (`free_the_wall`), going live (`enter_show_mode`), 20 minutes (`tick_tool_stage`). New in
  `tick_tool_stage`: the scan replaced, undone (`ScanStore::sync` drops it) or being turned.
- **Blackout and the live show.** The projector window draws the picture only when not blacked out
  (`outputs.rs`, `scan.as_ref().filter(|_| !blackout)` before `paint_pattern`), whatever the tool.
  `enter_tool_stage` refuses in show mode before it looks at which tool it is. Same code as *Grid*.
- **Light.** One still picture, lines of 200 on black. Worked out by hand at 1920 by 1080: mean 28.5
  beside about 38 to 42 for *Grid*.
- **No panic.** `reading` answers `None` outside the map and for a short `filled`; every way a scan's
  map is made (`invert`, `warp_projector_map`, `reorient`) keeps it as long as its size says. An empty
  map draws one black pixel. A map of another size is refused before (`OTHER_SIZE`).
- **Length.** `content.rs` is 996 lines of 1000: 13 added, 7 taken out, 6 more than before.
- **Tests.** The two in `tool_tests.rs` click the real Library and cannot pass without the tile. The
  step in the scan is 6 pixels where the wall's plane allows 1.9, so the fit cannot follow it.
- Not of the never-written-first kind: Blackout, the live keys and saving are used, not changed.

Fixed here:

- `it_is_no_brighter_than_the_grid_pattern`: the peak was compared with *Grid*'s, which is 255 (its
  border), so it could not fail. It now asks for exactly 200. The mean could already fail.
- `docs/reference/whats-new/0-16.md`: a line under `## New in 0.16.1`. Run `cargo xtask docs`.

Doubts, each a to-do:

- `rig-the-fine-grid-freezes-the-app-while-it-is-worked-out`: the press holds the UI thread, which also
  draws the projector windows. `from_fn_scoped` uses at most 4 threads, not all cores as said above.
  The same arithmetic in a small program took 0.35 to 0.4 s at 4K on a 4-core cloud machine, and 1.6 s
  when the scan has a lens. Never in a live show.
- `rig-ctrl-k-asks-the-shown-projector-about-the-fine-grid`: `library_list.rs` `everything` asks the
  first scanned projector, the press goes to the shown one. No test drives this tile through `Ctrl+K`.
