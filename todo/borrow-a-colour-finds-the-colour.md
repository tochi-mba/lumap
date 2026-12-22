---
id: borrow-a-colour-finds-the-colour
title: Borrow a Colour shows its ring on the wall and takes the colour
status: open
priority: 2
area: library
files: [crates/lumap-core/src/borrow_colour.rs]
depends: []
added: 2026-12-21
---
The tile promises a waiting ring, but the code that watches the ring is called by nothing, so only the phone can give it a colour, and one click fills the wall flat yellow. Hide the tile until the ring works, then flood along real edges. Formulas, colours and lines are in library-audit-light-2026-12-21.md in the session notes (audit of 2026-12-21: 1.5 out of 5).

## Docs & ADRs to update

docs/design/library.md.
