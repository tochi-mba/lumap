---
id: looks-falling-blocks-real-pieces
title: The falling blocks look: square cells, real pieces, line clears, and a name of its own
status: open
priority: 2
area: looks
files: [crates/lumap-sources/src/generator/looks.rs, crates/lumap-core/src/looks.rs, crates/lumap-core/src/project/generators.rs, crates/lumap-core/src/looks/occasions.rs]
depends: []
added: 2026-12-22
---
Split from looks-walls-doors-and-windows (Looks audit of 2026-12-22, 2 of 5). GeneratorKind::Blocks draws a fixed 10 by 10 grid of single blocks (crates/lumap-sources/src/generator/looks.rs, drop_column and stack_at). Wanted: cells counted from the surface's shape, as bauhaus does in crates/lumap-sources/src/generator/architectural.rs; real pieces; a full line clears (eased, never a flash). Tetris is somebody else's trademark: the tile needs another name, WHICH THE OWNER CHOOSES. Keep the old name as a search word, so people still find the look, and the kind as it is, so old shows open. Names: LOOKS in crates/lumap-core/src/looks.rs, the label in crates/lumap-core/src/project/generators.rs, the search words in crates/lumap-core/src/looks/occasions.rs (two lists and its tests). The CHANGELOG.md line says Tetris is now called ...

Safety, first: this look lights a room with people. Nowhere more than three rises of a tenth of full light in any second, at speed 10 and -10, with the music at any value on any frame; nothing pure white; safe by how it is drawn. Count it before and after on the drawn frames (most_rises in crates/lumap-sources/src/generator/window_tests.rs is the counter to copy). 8 ms a frame at 1920x1080 is the target. The kind, the saved form, the settings and the OSC addresses stay; an old show opens and shows the better drawing, and the CHANGELOG.md line says so. The library tile follows by itself; the stills need render_look_previews, then cargo xtask docs.

Done looks like: a test that a block is as wide as it is high at 1:2, 1:1 and 4:1; one that a full line clears; the stack's own tests in crates/lumap-sources/src/generator/looks.rs, the Blocks lines of crates/lumap-sources/src/generator/wall_tests.rs (black at 16.95 s, no jump at 17 s) and the ones in crates/lumap-sources/src/generator/helpers_tests.rs read against the new round; a UI test that types the old name in the Library's search and finds the renamed tile. Take the drawing first; the name waits for the owner.

## Docs & ADRs to update

- docs/design/looks.md, the stills in docs/images/looks/, CHANGELOG.md; then cargo xtask docs.
