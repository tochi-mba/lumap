---
id: controls-press-preview
title: Show where the light goes before a button is pressed, on every control that puts light on the wall
status: open
priority: 1
area: ui
files: [crates/lumap-app/src/editor/ghost_overlay.rs, crates/lumap-app/src/editor/canvas.rs]
depends: []
added: 2026-12-15
---
The other four shared pieces are in `crates/lumap-app/src/theme/switches.rs` and
`Editor::problem`. This one waits for the branch todos/room-parts, which builds a preview for the
room's own parts: widen that one, do not write a second.

Wanted: whatever control is pointed at **or has keyboard focus** sets one preview for the frame
(projector, outline, a few words), drawn on the canvas by the code that draws the assistant's
ghosts. On the wall only behind a flag the caller sets, never in show mode. Then use it on the
library tiles, *+ Add*, the looks and *Put light here*.

Rules by number: docs/plans/every-control.md.
