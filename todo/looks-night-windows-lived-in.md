---
id: looks-night-windows-lived-in
title: Night windows: windows of one size on any surface, with curtains and people
status: open
priority: 2
area: looks
files: [crates/lumap-sources/src/generator/looks.rs, crates/lumap-sources/src/generator/wall_tests.rs]
depends: []
added: 2026-12-22
---
Split from looks-walls-doors-and-windows (Looks audit of 2026-12-22, 2 of 5). GeneratorKind::Windows draws a fixed 6 by 5 grid (crates/lumap-sources/src/generator/looks.rs), stretched on a wide wall and squeezed on a door. Count the windows from the surface's shape, as bauhaus does in crates/lumap-sources/src/generator/architectural.rs. Then curtains and people in the windows.

Safety, first: this look lights a room with people. Nowhere more than three rises of a tenth of full light in any second, at speed 10 and -10, with the music at any value on any frame; nothing pure white; safe by how it is drawn. Count it before and after on the drawn frames (most_rises in crates/lumap-sources/src/generator/window_tests.rs is the counter to copy). 8 ms a frame at 1920x1080 is the target. The kind, the saved form, the settings and the OSC addresses stay; an old show opens and shows the better drawing, and the CHANGELOG.md line says so. The library tile follows by itself; the stills need render_look_previews, then cargo xtask docs.

Done looks like: a test on the drawn frames that a window is about the same size, against the short side, at 1:2, 1:1 and 4:1; one that a curtain or a person darkens part of a lit window; the_facade_looks_leave_their_gaps_black in crates/lumap-sources/src/generator/wall_tests.rs still holds; the golden case tests/golden/cases/looks.lumap.toml checked for this look and looked at.

## Docs & ADRs to update

- docs/design/looks.md, the stills in docs/images/looks/, CHANGELOG.md; then cargo xtask docs.
