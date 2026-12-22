---
id: hidden-strip-lights-under-anything
title: Hidden Strip Lights glow properly under any edge
status: open
priority: 2
area: library
files: [crates/lumap-session/src/room/whole.rs]
depends: []
added: 2026-12-21
---
Under, Above and Sides throw spikes on edges that are not level; the glow is a thin rim; when the surface it follows is renamed or deleted, or the show is rendered without the app, it floods the whole wall with flat light. Formulas, colours and lines are in library-audit-light-2026-12-21.md in the session notes (audit of 2026-12-21: 1.5 out of 5).

## Docs & ADRs to update

docs/design/library.md.
