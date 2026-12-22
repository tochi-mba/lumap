---
id: every-alphabet-and-emoji
title: Japanese, Arabic, Yoruba and emoji show properly on the wall
status: open
priority: 2
area: library
files: [crates/lumap-sources/src/status/canvas.rs]
depends: []
added: 2026-12-22
---
Letters the built-in font lacks print as boxes. System font fallback and proper shaping; needs a dependency and licence check. Exact numbers, file:line and pictures: library-audit-widgets-2026-12-21.md in the session notes (audit: 2 out of 5; still pictures seen, the UI only read). Wait for widgets-drawn-for-the-wall.

## Docs & ADRs to update

docs/design/widgets.md.
