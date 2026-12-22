---
id: the-finder-sees-a-door-as-bright-as-the-wall
title: The finder misses a brown door about as bright as its wall when the plaster has a grain
status: open
priority: 2
area: vision
files: [crates/lumap-vision/src/find/mod.rs, crates/lumap-vision/src/facets/mod.rs, crates/lumap-vision/tests/brown_door.rs]
depends: []
added: 2026-12-22
---
The picture that fails is drawn by `a_brown_door_about_as_bright_as_its_grainy_plaster_is_offered` in crates/lumap-vision/tests/brown_door.rs: a door of [160, 90, 50] on plaster of [120, 118, 112], with a grain that spreads 2.3 levels in the photo. To the eye it is plainly a brown door. That the finder misses it comes from a throwaway Python copy of its steps, not yet from a run of the Rust test: run that first, and if it passes delete this task.

Why, by that copy: both ways of finding it fail at once. (1) Regions of one colour: facets::segment sorts each pixel into steps of 18 levels without smoothing the photo first (its doc comment says "smoothed"), so a paint with a value near the border of a step flips between two with the least grain and falls into thousands of specks. This door's green is 90, exactly on one. It is luck of the paint: with the same grain, of five browns about this bright, [153, 99, 45] and [150, 95, 60] were found this way and [160, 90, 50], [165, 95, 55] and [140, 98, 70] were not. Without grain this door is found. (2) Edges: find_surfaces looks for them in grey only, where the door and the wall are 16 levels apart (102 and 118); the edge peaks near 35 and must reach 65 to start. In blue they are 62 apart. A dark brown door is found, through its edge or its region.

What to try first: look for edges in each colour channel, not only in grey. In the copy, edges taken from green or from blue find this door, and also the door of the First light tests ([160, 90, 50] with a rougher grain, 160x90), which grey misses. `refine_polygon` and `edge_support` read a grey gradient too (features/prepared.rs), so check that they do not pull the corners off or mark the door down.

Look before starting: `the-finder-sees-every-face` says a new finder exists on a branch that is not pushed. Run this test on it first; it may be cured there.

UI/UX: nothing new to press; one more real thing is offered after a scan.

Done looks like: both tests in tests/brown_door.rs pass with no change to them, the other finder tests stay green, and `cargo xtask scan-bench` on rooms 1 to 40 is no worse, with the table before and after in the change.

## Docs & ADRs to update

- User documentation pages: N/A unless docs/rig/scan.md says which things are missed.
- UI copy, glossary & validation: none expected.
- CHANGELOG.md: one line with the measured numbers.
- Architecture Decision Record: none expected.
