---
id: looks-plasma-in-colour
title: Plasma flows in colour, not grey fog
status: open
priority: 2
area: looks
files: [crates/lumap-sources/src/generator/mod.rs]
depends: []
added: 2026-12-22
---
Split from looks-drawn-ones-rebuilt (the Looks audit of 2026-12-22). "Plasma" (`GeneratorKind::Plasma`) is grey fog: one brightness, tinted pale blue. Give it colour, a rainbow or a slow coloured drop.

It is drawn in `generator/mod.rs` (944 lines, the limit is 1000): move it out to a file of its own rather than add to it. mod.rs, tests.rs, pool.rs and the slider tests draw Plasma as their example; `silence_draws_every_look_as_it_always_has` pins that the pump is exactly a dimmer tint for it. It is held by its rate in flashing.rs (two radians a second at speed 1): keep that true or change both. `render_look_previews` leaves the Classic looks out, so it makes no sheet of Plasma: draw one with `lumap render`. The golden tests/golden/generators.main.png and docs/images/generators.png change with it.

Done looks like: a test that its pixels differ in hue under a white tint.

Names, kinds, tints, settings and saved form stay as they are, so old shows open with the same look on the same surface. During a show nothing changes: blackout covers it. No new control.

Safety, before anything else. In any place never more than three rises of a tenth of full light in a second, at every speed from -10 to 10, with any music (count it with the pump of AudioPulse jumping between 0.7 and 1 on every frame), with any tint; nothing pure white. The old picture was not counted when this was split off: count it first. Anniversary, counted with a copy of the drawing, was over (up to fifteen a second), and the pump alone flashes any fill brighter than about 0.18 of full light: see `ink` in crates/lumap-sources/src/generator/hearts.rs for the curve that answers it, and hearts_tests.rs for the count. Take that curve out into a shared place rather than copy it.

Cost: 8 ms a frame at 1920x1080 is the target; put `generator_costs` before and after in the hand-back. flash_tests.rs and wall_tests.rs must stay green, changed only where the old picture was the fault.

## Docs & ADRs to update

- docs/design/looks.md (the row of the look) and `cargo xtask docs`; docs/terms.json if its words change.
- docs/images/looks and the site copy when it has a picture there; CHANGELOG.md (old shows show the new drawing).
- ADR: none expected.
