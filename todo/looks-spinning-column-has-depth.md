---
id: looks-spinning-column-has-depth
title: Spinning column has depth
status: open
priority: 2
area: looks
files: [crates/lumap-sources/src/generator/illusions.rs]
depends: []
added: 2026-12-22
---
Split on 2026-12-22 from looks-illusions-worth-filming (the Looks audit, "Illusions that amaze on a wall instead of eye tests"), which now holds Stepping feet only.

Wanted: depth in Spinning column (GeneratorKind::KineticColumn), so the dots read as a solid thing turning. Today column_dots draws 320 dots of one size, bright blue in front and dim amber behind. Two tests pin how it draws: the_dots_of_the_column_are_round, and in generator/mod.rs the_kinetic_column_and_the_night_sky_reuse_their_layers_and_draw_the_same (it must keep giving its layer back).

Safety, for this look as for every one: count the rises of a tenth of full light at every place, at speed 10 and -10, with the music treated as hostile (any pulse on any frame) and any tint: never more than three in a second. This look is drawn through AudioPulse::pump (render_live in generator/mod.rs), which can take three tenths off its colours on any frame, so with "Move with the music" on any large area over about 0.18 of full light can flash; the drawing in generator/illusions/stepping_feet.rs shows one way round it (nothing over 0.14) and what it costs in brightness. Safe by how it is drawn, not by an arm in project/flashing.rs. The name, category, settings and OSC address stay; an old show opens with the same look, drawn better. No whole surface at full white. 8 ms a frame.

Done looks like: a test on its frames that says what the change means for a person, the rise count at speed 10, the shared tests (flash_tests.rs, wall_tests.rs, no_generator_costs_many_times_what_the_others_do) green, and the sheet from render_look_previews looked at and committed.

## Docs & ADRs to update

- docs/design/looks.md (then cargo xtask docs); docs/terms.json if the blurb changes; CHANGELOG.md and docs/reference/whats-new/0-16.md, saying that old shows show the new one.
