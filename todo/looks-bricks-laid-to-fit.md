---
id: looks-bricks-laid-to-fit
title: Breathing bricks: bricks of one size on any surface, with relief
status: open
priority: 2
area: looks
files: [crates/lumap-sources/src/generator/looks.rs, crates/lumap-sources/src/generator/wall_tests.rs]
depends: []
added: 2026-12-22
---
Split from looks-walls-doors-and-windows (Looks audit of 2026-12-22, 2 of 5). GeneratorKind::Bricks draws a fixed 4 by 8 grid (crates/lumap-sources/src/generator/looks.rs), which becomes slabs on a wide wall and slivers on a door. Count the cells from the surface's shape, as bauhaus does in crates/lumap-sources/src/generator/architectural.rs (cols from c.ax, rows from c.ay). Give the bricks relief, so they look laid, not printed: relief in crates/lumap-sources/src/generator/helpers.rs is there for this (see looks-use-timed-and-relief).

The relief is written, not proved, on the branch of looks-use-timed-and-relief, which moves the look to crates/lumap-sources/src/generator/architectural/bricks.rs. Once that is merged only the count is left, and it belongs there: `cell` and `inside` (and the constants ACROSS and COURSES they read) should take the courses and bricks from the canvas's shape. The rise counter is then shared too (`helpers::rises`).

Safety, first: this look lights a room with people. Nowhere more than three rises of a tenth of full light in any second, at speed 10 and -10, with the music at any value on any frame; nothing pure white; safe by how it is drawn. Count it before and after on the drawn frames (most_rises in crates/lumap-sources/src/generator/window_tests.rs is the counter to copy). 8 ms a frame at 1920x1080 is the target. The kind, the saved form, the settings and the OSC addresses stay; an old show opens and shows the better drawing, and the CHANGELOG.md line says so. The library tile follows by itself; the stills need render_look_previews, then cargo xtask docs.

Done looks like: a test on the drawn frames that a brick is about the same size, against the short side, at 1:2, 1:1 and 4:1; the_facade_looks_leave_their_gaps_black in crates/lumap-sources/src/generator/wall_tests.rs still holds (it pins black at 0,0 and along the top at 100,0 to 100,2 and light at 100,16 of a 256 square); the golden case tests/golden/cases/looks.lumap.toml checked for this look and looked at.

## Docs & ADRs to update

- docs/design/looks.md, the stills in docs/images/looks/, CHANGELOG.md; then cargo xtask docs.
