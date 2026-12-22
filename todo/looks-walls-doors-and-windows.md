---
id: looks-walls-doors-and-windows
title: Bricks, Night windows, Tetris and Rain at a size that fits the surface
status: open
priority: 2
area: looks
files: [crates/lumap-sources/src/generator/architectural.rs,crates/lumap-sources/src/generator/door.rs,crates/lumap-sources/src/generator/window.rs]
depends: []
added: 2026-12-22
---
From the Looks audit of 2026-12-22 (2 of 5; notes file library-audit-looks-2026-12-21.md has the maths for the ten worst). Fixed grids become slabs on a wall and slivers on a door: count cells from the shape as Bauhaus does. Relief in the bricks, curtains and people in the windows, real pieces and line clears in Tetris (check the trademarked name). Window light 1.8 times larger.

## Docs & ADRs to update

docs/design/looks.md or the page that lists the looks, then cargo xtask docs.
