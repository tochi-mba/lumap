---
id: room-words-as-smoke
title: New room effect: Words as smoke, your shadow burns the text off the wall
status: open
priority: 2
area: library
files: [crates/lumap-vision/src/room_fx/mod.rs]
depends: []
added: 2026-12-21
---
Lines of text on the wall (your message, the song's words, today's list) turn to smoke where a shadow or a controller's light touches them, the letters curl up along real edges, and drift back as other words. After Lozano-Hemmer's Airborne pieces. Reuses the glyphs of letters.rs. From the TouchDesigner research of 2026-12-21. Several controllers and no controller, no camera, the effect kit, a dark wall and leaving it running are all thought through before it counts as done.

## Docs & ADRs to update

docs/design/room-effects.md or docs/design/library.md, whichever lists it.
