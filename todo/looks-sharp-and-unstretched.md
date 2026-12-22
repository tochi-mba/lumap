---
id: looks-sharp-and-unstretched
title: Looks are drawn sharp, at the surface's own shape, with a glow
status: open
priority: 1
area: looks
files: [crates/lumap-sources/src/generator/mod.rs, crates/lumap-sources/src/generator/scenes.rs]
depends: []
added: 2026-12-22
---
From the Looks audit of 2026-12-22 (2 of 5; notes file library-audit-looks-2026-12-21.md has the maths for the ten worst). A look is drawn at 256 pixels and enlarged 5.6 times on a full HD wall, and tall art is stretched 3.2 times too wide. Draw at 512 (measure the cost first), at the shape of the surface, crop when the shapes are within 1.35 and else show the picture whole with soft mirrored sides; one shared glow pass at quarter size.

## Added 2026-12-22 (todo review: what is wanted in full, where it lives, UI/UX, done; read from the code, not run)

What is wanted, look by look.
- A look is drawn at 256 pixels (`GENERATOR_SIZE` in `native_size`) and enlarged 5.6 times on a full HD wall, so it is soft. Draw at 512, after measuring what that costs.
- Tall art is stretched 3.2 times too wide on a wide surface. Draw at the shape of the surface. When the surface and the art are within 1.35 of each other in shape, crop; otherwise show the picture whole, with soft mirrored sides filling the rest.
- One shared glow pass at quarter size, for every look, in place of each look glowing by itself.

Where it lives.
- `native_size` and the function under it that picks a size for a place by its `aspect`, and `render_sized`, in `crates/lumap-sources/src/generator/mod.rs` (924 lines: the glow pass goes in a new file).
- The photograph scenes that keep their own shape: `crates/lumap-sources/src/generator/scenes.rs`.
- `what_is_round_stays_round_on_a_wall_that_is_not_square` and `a_scene_from_a_tall_photograph_is_drawn_tall` in `generator/wall_tests.rs` are the tests this must keep and extend.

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

This change is the one that decides the cost of every look, so measure first, as the to-do
says: `generator_costs` at 256 and at 512 for every kind, the table in the hand-back. Four
times the pixels is about four times the time. If the slowest looks pass 8 ms at 512, draw
those at 384 or keep them at 256 and say which; `looks-drawn-by-the-graphics-card` is the real
answer for them. The preview tiles in the Library must stay small and cheap
(`look_preview` in `crates/lumap-app/src/editor/panels/steps/content_previews.rs`).

Done looks like: a test that a look on a 1920x1080 surface is drawn at 512 or more on its long side; a test that a tall scene on a wide surface is whole, not stretched (a circle in it stays round), with mirrored sides, and that within 1.35 it is cropped; a test that the glow pass adds light only near bright parts and leaves black black; the cost table; a golden or a render looked at for one look on a door and on a wide wall.

## Docs & ADRs to update

docs/design/looks.md or the page that lists the looks, then cargo xtask docs.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: audit C17: 'Draw at 512' only if the measured cost fits the 8 ms frame; if not, that step is done on the graphics card by looks-drawn-by-the-graphics-card (now priority 1), not by doubling the CPU size.
