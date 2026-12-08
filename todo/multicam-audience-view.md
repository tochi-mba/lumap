---
id: multicam-audience-view
title: 'Looks right from here': draw in the audience camera's picture across every surface
status: open
priority: 2
area: render
files: [crates/lumap-vision/src/room_view.rs, crates/lumap-app/src/editor/room_view.rs]
depends: [multicam-scan, whole-room-canvas]
added: 2026-12-08
---
The whole-room canvas built from the Audience view's map instead of Main's: content drawn in that camera's picture lines up perfectly from that spot across walls, corners and the box (anamorphic illusions). The preview shows the room as the audience sees it; the phone remote shows it too. Done: render test, docs with a picture. See docs/plans/multi-camera.md.
