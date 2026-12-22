---
id: looks-walls-doors-and-windows
title: Bricks, Night windows, Tetris and Rain at a size that fits the surface
status: open
priority: 2
area: looks
files: [crates/lumap-sources/src/generator/architectural.rs, crates/lumap-sources/src/generator/door.rs, crates/lumap-sources/src/generator/window.rs]
depends: []
added: 2026-12-22
---
From the Looks audit of 2026-12-22 (2 of 5; notes file library-audit-looks-2026-12-21.md has the maths for the ten worst). Fixed grids become slabs on a wall and slivers on a door: count cells from the shape as Bauhaus does. Relief in the bricks, curtains and people in the windows, real pieces and line clears in Tetris (check the trademarked name). Window light 1.8 times larger.

## Added 2026-12-22 (todo review: what is wanted in full, where it lives, UI/UX, done; read from the code, not run)

What is wanted, look by look.
- "Breathing bricks" (`GeneratorKind::Bricks`), "Night windows" (`Windows`), "Tetris" (`Blocks`) and the rain look draw a fixed grid, which becomes slabs on a wide wall and slivers on a door. Count the cells from the surface's shape, as Bauhaus does (`bauhaus` in `crates/lumap-sources/src/generator/architectural.rs`).
- Bricks: relief, so they look laid, not printed (`relief` in `generator/helpers.rs` is there for this; see `looks-use-timed-and-relief`).
- Night windows: curtains and people in the windows.
- Tetris: real pieces and line clears. "Tetris" is a trademark: the look needs another name on the tile (the owner chooses it), with the old name kept as a search word so people still find it and old shows still open.
- Window light 1.8 times larger (`crates/lumap-sources/src/generator/window.rs`).

Where it lives.
- Bricks, Windows and Blocks are drawn in `crates/lumap-sources/src/generator/looks.rs` (`drop_column`, `stack_at` are the Tetris stack).
- The door and window light looks: `crates/lumap-sources/src/generator/door.rs` and `window.rs`, with `door_tests.rs` and `window_tests.rs`.
- Names: `LOOKS` in `crates/lumap-core/src/looks.rs`, the labels in `crates/lumap-core/src/project/generators.rs`, the search words in `crates/lumap-core/src/looks/occasions.rs` (which names "Tetris" in two lists and in its tests).
- "Rain" in the title: say which look is meant ("Rain on glass" is in `looks-fire-water-and-sky`) before starting.

Where the audit's numbers are. The notes file named above is in the owner's session notes, not in
the repository. Without it, make the pictures again: the ignored test `render_look_previews`
(`crates/lumap-sources/src/generator/looks.rs`) writes every look at three moments to
`docs/images/looks/<kind>.png`, and that sheet, looked at, is the evidence.

UI/UX. A person notices only that the look is better; nothing new is pressed.
- The names on the tiles, the categories, the settings ("Speed", "Tint", "Move with the music",
  the dial) and the OSC addresses stay as they are, so a person finds each look where it was
  (Design workspace, Library tab, "Looks") and cues and controllers keep working.
- A show saved before this change opens with the same look on the same surface. It will look
  different, because it is drawn better: say so in the `CHANGELOG.md` line ("Campfire now has
  tongues and sparks; old shows show the new one").
- The tile's picture is the Library's own moving preview, so it follows the new drawing with
  no extra work. The stills in the guide and on the site do not: run `render_look_previews`,
  look at the sheet, and commit the images with the change (`docs/design/looks.md`, then
  `cargo xtask docs`).
- During a show nothing changes: a look draws inside its surface and blackout covers it.
- No new control, so nothing new to name for a screen reader.

Safety and cost, for every look touched.
- `no_generator_flashes_more_than_three_times_a_second_at_any_speed`
  (`crates/lumap-sources/src/generator/flash_tests.rs`) must pass; a look that now answers the
  beat harder is the one to watch.
- No large area at full white: a rebuilt look is brighter in places, so check the sheet for
  whole surfaces at 255.
- 8 ms a frame is the target for a look on one surface at 1920x1080. Run the ignored test
  `generator_costs` in `generator/mod.rs` in release before and after, and put both numbers
  for each look touched in the hand-back. `no_generator_costs_many_times_what_the_others_do`
  must stay green.
- The tests that hold the looks to a wall (`generator/wall_tests.rs`: black where nothing
  shines, no jump where a loop comes round, round things stay round) must pass, changed only
  where the old picture was the fault, with a comment that says why.

The renamed tile is the one thing here a person must find again: the Library's search finds
it under the old word, the guide's line carries both names once, and the `CHANGELOG.md` line
says "Tetris is now called ...".

Done looks like: tests on the drawn frames that a brick, a window and a block are about the same size in centimetres on a door-shaped and a wall-shaped surface (count cells at two shapes); a line of blocks clears; the window light is 1.8 times its old size; a UI test types the old name in the Library's search and finds the renamed tile; `the_facade_looks_leave_their_gaps_black` in `wall_tests.rs` still holds.

Split when taken.
1. Cells counted from the shape, for all of them.
2. Relief in the bricks; curtains and people in the windows.
3. Real pieces and line clears, and the new name.

## Docs & ADRs to update

docs/design/looks.md or the page that lists the looks, then cargo xtask docs.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: audit section 5: 'Tetris' is somebody else's trademark; the body already asks for another name on the tile. The owner chooses the name.
