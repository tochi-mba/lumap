---
id: looks-scenes-that-live
title: The painted scenes move: depth, a living subject, something happening every half minute
status: open
priority: 1
area: looks
files: [crates/lumap-sources/src/generator/scenes_odyssey.rs]
depends: []
added: 2026-12-22
---
From the Looks audit of 2026-12-22 (2 of 5; notes file library-audit-looks-2026-12-21.md has the maths for the ten worst). Scenes are stills with a brightness wash on a 12 s loop, framed twice in black. Crop the bounds, 1.5 percent parallax from depth, a moving subject, an event every 20 to 40 s. Airlock, hallway, forest and storm first: they already read as openings in the wall.

## Added 2026-12-22 (todo review: what is wanted in full, where it lives, UI/UX, done; read from the code, not run)

What is wanted, look by look.
The painted scenes ("Abyssal hallway", "Orbital airlock" and the others drawn from a photograph) are stills with a brightness wash on a 12 s loop, and each is framed twice in black. Wanted, for each scene:
- crop to the picture's own bounds, so the double black frame goes;
- depth: the far part moves 1.5 percent against the near part (parallax), so it reads as an opening in the wall;
- a living subject that moves (a figure, a fish, a train);
- an event every 20 to 40 s (a light passes, a door opens), so there is something to wait for.
Do the airlock, the hallway, the forest and the storm first (`OrbitalAirlock`, `AbyssalHallway`, `PaperForest`, `UkiyoeStorm`): they already read as openings in the wall.

Where it lives.
- `crates/lumap-sources/src/generator/scenes_odyssey.rs` (782 lines) and `scenes.rs` (736 lines); both are near the 1000-line limit, so new code goes in new files.
- Their sizes are in `native_size` in `crates/lumap-sources/src/generator/mod.rs` (256 by 456 for the tall ones).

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

Done looks like: for each of the four scenes, tests on the drawn frames: no black frame inside the picture's bounds (`a_photograph_ends_in_black_on_every_side` in `wall_tests.rs` still holds at the outer edge); two frames 10 s apart differ where the subject is; over 60 s there is at least one event; the far part shifts against the near part and by no more than 1.5 percent. The sheet looked at and committed.

Split when taken.
1. The four named scenes.
2. The remaining scenes, a few per change.

## Docs & ADRs to update

docs/design/looks.md or the page that lists the looks, then cargo xtask docs.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: Waits on the owner: D4 (the licence of the painted scene art in assets/scenes/SOURCES.md: keep and animate the stills, or redraw in code; it must be free to use and ship).
