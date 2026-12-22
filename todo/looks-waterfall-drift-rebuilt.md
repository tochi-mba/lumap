---
id: looks-waterfall-drift-rebuilt
title: Waterfall drift amazes on a wall, or leaves the shelf
status: open
priority: 2
area: looks
files: [crates/lumap-sources/src/generator/illusions.rs, crates/lumap-core/src/looks.rs]
depends: []
added: 2026-12-22
---
Split on 2026-12-22 from looks-illusions-worth-filming (the Looks audit, "Illusions that amaze on a wall instead of eye tests"), which now holds Stepping feet only.

The audit gave it 1 of 5: it is an eye test, not something to film. Rebuild it so it amazes on a wall, or take it off the shelf. Off the shelf means out of LOOKS (crates/lumap-core/src/looks.rs) only: the kind stays, so an old show that uses it still opens and draws, and BEST, FEATURED and looks/occasions.rs must not name it. Rebuild or remove is the choice of the owner: ask before removing. If it leaves: the count of looks in docs/design/looks.md and site/index.html goes down, its line in the guide goes, a test opens a literal old show file that uses it and finds it drawn, and a UI test finds no tile for it in the Library. It is GeneratorKind::Waterfall, drawn with waterfall_flow and waterfall_dot. It has an arm in project/flashing.rs (WATERFALL_RADIANS_PER_SECOND) and is held at speed 4.9; flash_tests.rs uses it as one of the looks that flash when drawn at speed 8, and wall_tests.rs checks 9 s.

Safety, for this look as for every one: count the rises of a tenth of full light at every place, at speed 10 and -10, with the music treated as hostile (any pulse on any frame) and any tint: never more than three in a second. This look is drawn through AudioPulse::pump (render_live in generator/mod.rs), which can take three tenths off its colours on any frame, so with "Move with the music" on any large area over about 0.18 of full light can flash; the drawing in generator/illusions/stepping_feet.rs shows one way round it (nothing over 0.14) and what it costs in brightness. Safe by how it is drawn, not by an arm in project/flashing.rs. The name, category, settings and OSC address stay; an old show opens with the same look, drawn better. No whole surface at full white. 8 ms a frame.

Done looks like: a test on its frames that says what the change means for a person, the rise count at speed 10, the shared tests (flash_tests.rs, wall_tests.rs, no_generator_costs_many_times_what_the_others_do) green, and the sheet from render_look_previews looked at and committed.

## Docs & ADRs to update

- docs/design/looks.md (then cargo xtask docs); docs/terms.json if the blurb changes; CHANGELOG.md and docs/reference/whats-new/0-16.md, saying that old shows show the new one.
