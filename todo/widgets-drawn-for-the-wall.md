---
id: widgets-drawn-for-the-wall
title: Widgets and clocks fit their surface, are sharp, move, and never show a box for a letter
status: open
priority: 1
area: library
files: [crates/lumap-sources/src/widget/mod.rs]
depends: []
added: 2026-12-22
---
The shared part, first and alone: shape, sharpness with a cached still layer, frame, larger brighter words, motion while something changes, slow drift against burn-in, colour limiter that keeps the hue, missing letters skipped and named in the inspector. Countdown's default date 2026-12-31 becomes the next New Year. Exact numbers, file:line and pictures: library-audit-widgets-2026-12-21.md in the session notes (audit: 2 out of 5; still pictures seen, the UI only read). Wait for widgets-drawn-for-the-wall.

## Docs & ADRs to update

docs/design/widgets.md.
