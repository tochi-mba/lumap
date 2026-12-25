---
id: looks-illusions-worth-filming
title: Illusions that amaze on a wall instead of eye tests
status: open
priority: 2
area: looks
files: [crates/lumap-sources/src/generator/illusions.rs]
depends: []
added: 2026-12-22
---
From the Looks audit of 2026-12-22 (2 of 5; notes file library-audit-looks-2026-12-21.md has the maths for the ten worst). Stepping feet, Lilac chaser and Waterfall drift score 1: rebuild or take off the shelf (old shows still open). More cells on Cafe wall, a shaded cylinder for Barber pole, fog and lit walls in Infinite shaft, depth in Spinning column.

## Added 2026-12-22 (todo review: what is wanted in full, where it lives, UI/UX, done; read from the code, not run)

What is wanted, look by look.
- "Stepping feet", "Lilac chaser" and "Waterfall drift" (`GeneratorKind::Waterfall`) score 1 of 5: they are eye tests, not something to film. Rebuild each so it amazes on a wall, or take it off the shelf. Off the shelf means out of `LOOKS` only: the kind stays, so an old show that uses it still opens and draws.
- "Cafe wall": more cells, so the slant shows on a wall.
- "Barber pole": a shaded cylinder, so it reads as a pole.
- "Infinite shaft" (`GeneratorKind::InfiniteTunnel`): fog and lit walls, so it has depth.
- "Spinning column" (`GeneratorKind::KineticColumn`): depth.
Rebuild or remove is the owner's choice for each of the three; if this is taken without an answer, rebuild one, show the sheet, and ask before removing any.

Where it lives.
- All of them are drawn in `crates/lumap-sources/src/generator/illusions.rs` (406 lines; `cafe_shift`, `lilac_discs`, `waterfall_flow`, `column_dots`).
- The shelf is `LOOKS` in `crates/lumap-core/src/looks.rs`; `BEST` beside it and the search words in `crates/lumap-core/src/looks/occasions.rs` name looks too and must not point at one that left.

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

If a look leaves the shelf: the count of looks in `docs/design/looks.md` and `site/index.html`
("59 looks") goes down, its line in the guide goes, and a test opens a literal old show file
that uses it and finds it drawn. Nothing is deleted from a person's show.

Done looks like: a test per rebuilt look on its frames; for a look taken off the shelf, the old-file test above and a UI test that its tile is not in the Library; the sheet looked at and committed. Illusions flash easily: the flash test at speed 10 is the one that matters here.

## Docs & ADRs to update

docs/design/looks.md or the page that lists the looks, then cargo xtask docs.
