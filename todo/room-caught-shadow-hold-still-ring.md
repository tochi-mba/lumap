---
id: room-caught-shadow-hold-still-ring
title: Effects that take a shadow can draw how close it is to being taken
status: open
priority: 3
area: library
files: [crates/lumap-session/src/vision_catch.rs]
depends: []
added: 2026-12-20
---
ShadowCatcher::stability() measures how far a pose is from being taken, but only the caught shadow is published in Seen. Publish it, so Keep your shadow and Hold that shape draw their closing ring from the real progress. Done when a session test sees the number rise to 1 as a shape holds still.

## Docs & ADRs to update

- The page under docs/ that describes it, docs/terms.json for new names, CHANGELOG.md.
