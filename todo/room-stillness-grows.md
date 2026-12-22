---
id: room-stillness-grows
title: New room effect: Hold still, flowers grow while you do and scatter when you move
status: open
priority: 1
area: library
files: [crates/lumap-vision/src/room_fx/mod.rs]
depends: []
added: 2026-12-21
---
teamLab's idea, on real edges: stay still and flowers climb the shelf and door nearest you; move and they all blow off at once, down to the real floor and shelves. Kind to a camera a second late, since growing takes seconds. A controller held still grows its own colour; a shake scatters. With no camera or controller it follows the music's quiet parts. From the TouchDesigner research of 2026-12-21. Several controllers and no controller, no camera, the effect kit, a dark wall and leaving it running are all thought through before it counts as done.

## Docs & ADRs to update

docs/design/room-effects.md or docs/design/library.md, whichever lists it.
