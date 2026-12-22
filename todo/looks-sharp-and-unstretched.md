---
id: looks-sharp-and-unstretched
title: Looks are drawn sharp, at the surface's own shape, with a glow
status: open
priority: 1
area: looks
files: [crates/lumap-sources/src/generator/mod.rs,crates/lumap-sources/src/generator/scenes.rs]
depends: []
added: 2026-12-22
---
From the Looks audit of 2026-12-22 (2 of 5; notes file library-audit-looks-2026-12-21.md has the maths for the ten worst). A look is drawn at 256 pixels and enlarged 5.6 times on a full HD wall, and tall art is stretched 3.2 times too wide. Draw at 512 (measure the cost first), at the shape of the surface, crop when the shapes are within 1.35 and else show the picture whole with soft mirrored sides; one shared glow pass at quarter size.

## Docs & ADRs to update

docs/design/looks.md or the page that lists the looks, then cargo xtask docs.
