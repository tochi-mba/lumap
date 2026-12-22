---
id: looks-disco-five-hues
title: Disco floor has five hues that travel in waves and step on the beat
status: open
priority: 2
area: looks
files: [crates/lumap-sources/src/generator/looks.rs, crates/lumap-core/src/project/flashing.rs]
depends: []
added: 2026-12-22
---
Split from looks-drawn-ones-rebuilt (the Looks audit of 2026-12-22). "Disco floor" (`GeneratorKind::Disco`, drawn in `looks.rs`) is one pink in slabs. Five hues that travel in waves and step on the beat.

This one flashes by design today: each tile is on or off at random every beat, at once, and it is safe only because flashing.rs holds it at speed 1.5. Better if a tile changes hue at the same light. Four tests pin the present drawing: `drawn_as_fast_as_they_are_set_these_would_flash_too_often`, `a_speed_or_a_pattern_changed_while_it_runs_is_held_too` and `the_music_adds_no_flash_to_a_floor_that_flashes_by_itself` in flash_tests.rs, and the black share and brightness in `the_facade_looks_leave_their_gaps_black` in wall_tests.rs. The first says that it does flash: if it no longer does, its rate in flashing.rs, the table in docs/design/looks.md and that test change together. That is light on people: have it reviewed. The golden tests/golden/looks.main.png changes with it.

Done looks like: a test that the drawn floor shows five hues over a bar, and that a wave crosses it.

Names, kinds, tints, settings and saved form stay as they are, so old shows open with the same look on the same surface. During a show nothing changes: blackout covers it. No new control.

Safety, before anything else. In any place never more than three rises of a tenth of full light in a second, at every speed from -10 to 10, with any music (count it with the pump of AudioPulse jumping between 0.7 and 1 on every frame), with any tint; nothing pure white. The old picture was not counted when this was split off: count it first. Anniversary, counted with a copy of the drawing, was over (up to fifteen a second), and the pump alone flashes any fill brighter than about 0.18 of full light: see `ink` in crates/lumap-sources/src/generator/hearts.rs for the curve that answers it, and hearts_tests.rs for the count. Take that curve out into a shared place rather than copy it.

Cost: 8 ms a frame at 1920x1080 is the target; put `generator_costs` before and after in the hand-back. flash_tests.rs and wall_tests.rs must stay green, changed only where the old picture was the fault.

## Docs & ADRs to update

- docs/design/looks.md (the row of the look) and `cargo xtask docs`; docs/terms.json if its words change.
- docs/images/looks and the site copy when it has a picture there; CHANGELOG.md (old shows show the new drawing).
- ADR: none expected.
