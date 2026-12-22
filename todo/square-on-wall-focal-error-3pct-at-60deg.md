---
id: square-on-wall-focal-error-3pct-at-60deg
title: Square on the wall holds 3 % with a focal length 5 % off, also at 60 degrees
status: open
priority: 2
area: scan
files: [crates/lumap-vision/src/calib/directions.rs]
depends: []
added: 2026-12-20
---
Left from straight-on-by-the-rooms-own-edges: with a focal length 5 % off the square's aspect error reaches 4.2 % on a wall turned 60 degrees (directions_tests.rs allows it above 50 degrees) and the diagonals are not checked there; the task asked for 3 %. Polish the focal length or bound the error, and tighten the test to 3 % for aspect and diagonals at every turn. The rig check is tryout/straight-on-square-on-the-slanted-wall.md.

Where it lives (checked 2026-12-22): the maths is in crates/lumap-vision/src/calib/directions.rs
and its tests in crates/lumap-vision/src/calib/directions_tests.rs (the test that allows the
larger error above 50 degrees is the one to tighten). The rig card
tryout/straight-on-square-on-the-slanted-wall.md exists. `straight-on-by-the-rooms-own-edges` is
no longer on the list: its main part is done.

What a person notices: a square or a circle put on a wall that turns away from the projector is a
little too wide or too tall. At 60 degrees and a focal length 5 % off it is 4.2 % out, which the
eye sees on a circle.

Done looks like: `directions_tests.rs` asks for 3 % at every turn from 0 to 60 degrees, for the
aspect and for both diagonals, with the focal length 5 % low and 5 % high, and passes. If the
error cannot be brought under 3 % by polishing the focal length, the task ends with the bound
written in the test and in docs/rig/scan-details.md ("on a wall turned more than N degrees,
shapes are within M %"), and the surface says "about" as the guessed shapes already do. The rig
card is run by the owner and its result noted here.

UI/UX: No new UI: nothing to press and no new words. The only thing a person sees is shapes that
are more square on slanted walls. If the bound is kept instead, the one sentence goes in
docs/rig/scan-details.md. CHANGELOG line: "Squares stay square on walls that turn away".

Size: one change.

## Docs & ADRs to update

- The page that describes it under docs/, docs/terms.json for new names, CHANGELOG.md.

Note (2026-12-22, crew4-square-on-wall-focal-error-3pct-at-60deg): Written 2026-12-22, not built or run: see docs/plans/untested/square-on-wall-focal-error-3pct-at-60deg.md

Note (2026-12-22, crew4-square-on-wall-focal-error-3pct-at-60deg): Left: a camera held exactly level cannot learn its focal length from one wall, so a 5 % error still costs 3.8 % at 60 degrees (bound in docs/rig/scan-details.md; the cure is the-phones-focal-length); surfaces made from an outline (outline_surface/shape.rs) still use the unpolished guess; the rig card is not run.

Note (2026-12-22, crew4-square-on-wall-focal-error-3pct-at-60deg): Reworked 2026-12-22, not built or run: one wall may change a shape by at most 1 %, because edges out of level look exactly like a wrong focal length. So 3 % at 60 degrees with a guess 5 % off holds only for level edges and a camera tilted about 4 degrees or more; a level camera (3.8 %), crooked edges (up to 4.8 %) and a guess 15 % off (about 10 %) stay open for the-phones-focal-length.
