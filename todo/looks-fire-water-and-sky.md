---
id: looks-fire-water-and-sky
title: Campfire, Northern lights, Rain on glass, Candlelight and Blossoms with real shape
status: open
priority: 2
area: looks
files: [crates/lumap-sources/src/generator/nature.rs,crates/lumap-sources/src/generator/hearth.rs,crates/lumap-sources/src/generator/seasonal.rs]
depends: []
added: 2026-12-22
---
From the Looks audit of 2026-12-22 (2 of 5; notes file library-audit-looks-2026-12-21.md has the maths for the ten worst). Campfire is an orange fog bank, Northern lights clip to blobs after 20 s, Rain on glass is a few faint rings, Blossoms are rice grains. Tongues and sparks, rays with a soft limit, sliding drops, a wick and wax, bigger petals from a branch. The orange tint kills the heat: use 1, .92, .8.

## Added 2026-12-22 (todo review: what is wanted in full, where it lives, UI/UX, done; read from the code, not run)

What is wanted, look by look.
- "Campfire" (`GeneratorKind::Fire`): an orange fog bank. Draw tongues of flame and rising sparks. Its tint kills the heat: use 1, .92, .8 in place of the orange.
- "Northern lights" (`GeneratorKind::Aurora`): clips to blobs after 20 s. Draw rays, with a soft limit on brightness so it never clips.
- "Rain on glass" (`GeneratorKind::Water`): a few faint rings. Draw drops that slide down the glass.
- "Candlelight" (`GeneratorKind::Candle`): give it a wick and wax, so it is a candle and not a glow.
- "Blossoms" is "Cherry blossoms" (`GeneratorKind::CherryDrift`). The petals are rice grains: draw bigger petals that fall from a branch.

Where it lives.
- Fire, Aurora, Candle and Water ("Rain on glass", with `drops`) are drawn in `crates/lumap-sources/src/generator/nature.rs`.
- The petals are `petals` in `crates/lumap-sources/src/generator/seasonal.rs`.
- `crates/lumap-sources/src/generator/hearth.rs` holds embers and sparks (`spark`) that the fire can reuse.
- Tints and blurbs: `LOOKS` in `crates/lumap-core/src/looks.rs`.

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

Done looks like: a test for each look on the drawn frames (the fire has separate bright tongues and sparks above them; the northern lights never reach full level in 60 s; a drop on the glass is lower a second later; the candle has a dark wick inside its flame; a petal is at least a set number of pixels across); the sheet looked at and committed; `water_fire_and_sky_are_black_where_nothing_burns_or_shines` in `wall_tests.rs` still holds.

## Docs & ADRs to update

docs/design/looks.md or the page that lists the looks, then cargo xtask docs.
