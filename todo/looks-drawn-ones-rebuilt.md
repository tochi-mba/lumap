---
id: looks-drawn-ones-rebuilt
title: Anniversary, Kaleido, Plasma, Radar and Disco drawn properly
status: open
priority: 2
area: looks
files: [crates/lumap-sources/src/generator/looks.rs]
depends: []
added: 2026-12-22
---
From the Looks audit of 2026-12-22 (2 of 5; notes file library-audit-looks-2026-12-21.md has the maths for the ten worst). Hearts look like molars, Kaleido is a purple blur, Plasma is grey fog, Disco is one pink in slabs: a true heart outline, coloured glass facets, a rainbow or drop, five hues in waves on the beat.

## Added 2026-12-22 (todo review: what is wanted in full, where it lives, UI/UX, done; read from the code, not run)

What is wanted, look by look.
- "Anniversary" (`GeneratorKind::Hearts`): the hearts look like molars. Draw a true heart outline (two round lobes, one point), large enough to read at 3 m.
- "Kaleido" (`GeneratorKind::Kaleidoscope`): a purple blur. Draw coloured glass facets with clear edges that turn.
- "Plasma": grey fog. Give it colour, a rainbow or a slow coloured drop.
- "Radar": named in the title; the text above does not say what is wrong with it. Look at its sheet first and write the fault into this to-do before changing it.
- "Disco floor" (`GeneratorKind::Disco`): one pink in slabs. Five hues that travel in waves and step on the beat.

Where it lives.
- Hearts, Kaleidoscope and Disco are drawn in `crates/lumap-sources/src/generator/looks.rs` (560 lines).
- Plasma and Radar are drawn in `crates/lumap-sources/src/generator/mod.rs` (924 lines: move them out to a file of their own rather than add to it).
- Their names, tints and blurbs are in `LOOKS` in `crates/lumap-core/src/looks.rs`.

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

Done looks like: a test for each look that proves the fault is gone on the drawn frame, not by eye alone (the heart has two lobes and one point; Kaleido has at least a set number of distinct hues with sharp borders; Plasma is not grey: its pixels differ in hue; Disco shows five hues over a bar); the sheet from `render_look_previews` looked at and committed; the existing UI test that clicks a look in the Library (`crates/lumap-app/src/editor/ui_tests/looks_tests.rs`) still passes, since the names did not change.

## Docs & ADRs to update

docs/design/looks.md or the page that lists the looks, then cargo xtask docs.
