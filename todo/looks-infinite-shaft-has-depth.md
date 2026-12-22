---
id: looks-infinite-shaft-has-depth
title: Infinite shaft has fog and lit walls
status: open
priority: 2
area: looks
files: [crates/lumap-sources/src/generator/illusions.rs]
depends: []
added: 2026-12-22
---
Split on 2026-12-22 from looks-illusions-worth-filming (the Looks audit, "Illusions that amaze on a wall instead of eye tests"), which now holds Stepping feet only.

Wanted: fog and lit walls in Infinite shaft (GeneratorKind::InfiniteTunnel), so it has depth. Today it is square frames in log depth, alternately periwinkle and amber, on black. Its rate is SHAFT_FRAMES_PER_SECOND in project/flashing.rs, which holds it at speed 3.7; flash_tests.rs uses it as one of the looks that flash when drawn at speed 8. It is in BEST.

Safety, for this look as for every one: count the rises of a tenth of full light at every place, at speed 10 and -10, with the music treated as hostile (any pulse on any frame) and any tint: never more than three in a second. This look is drawn through AudioPulse::pump (render_live in generator/mod.rs), which can take three tenths off its colours on any frame, so with "Move with the music" on any large area over about 0.18 of full light can flash; the drawing in generator/illusions/stepping_feet.rs shows one way round it (nothing over 0.14) and what it costs in brightness. Safe by how it is drawn, not by an arm in project/flashing.rs. The name, category, settings and OSC address stay; an old show opens with the same look, drawn better. No whole surface at full white. 8 ms a frame.

Done looks like: a test on its frames that says what the change means for a person, the rise count at speed 10, the shared tests (flash_tests.rs, wall_tests.rs, no_generator_costs_many_times_what_the_others_do) green, and the sheet from render_look_previews looked at and committed.

## Docs & ADRs to update

- docs/design/looks.md (then cargo xtask docs); docs/terms.json if the blurb changes; CHANGELOG.md and docs/reference/whats-new/0-16.md, saying that old shows show the new one.
