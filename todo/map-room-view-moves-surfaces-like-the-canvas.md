---
id: map-room-view-moves-surfaces-like-the-canvas
title: The whole-room view has side handles, snapping and arrow keys like the projector view
status: open
priority: 2
area: ui
files: [crates/lumap-app/src/editor/panels/steps/map_views.rs, crates/lumap-app/src/editor/handles.rs, crates/lumap-app/src/editor/handles/drag.rs]
depends: []
added: 2026-12-22
---
Split out of a grab-bag to-do on 2026-12-22; checked by reading the code then, nothing was run.

**What is true today.** `draw_surface_view_handles` in `map_views.rs` draws corners and control points only. Side handles, snapping and the arrow-key nudge live in `handles.rs` and `handles/drag.rs`, which serve the projector view. `room_canvas.rs` selects a surface on a click and no more.

**What a person meets.** Somebody fits a door in the room view, reaches for its side or presses an arrow key, and nothing happens, though the same surface does both one tab away.

**Done looks like.** In the room view a side can be dragged, a corner snaps to the same lines, and the arrows nudge the active handle by the same steps (Shift, Alt) with one undo step each. Kittests drag a side by its accessible name, drag a corner near a line and press an arrow, and compare the surface with the same act in the projector view.

**UI/UX.** Every handle has a name like the corners already have ("<surface> view corner 1", so "<surface> view side top"). Snap lines look as on the canvas. The status bar says the same keys. The phone does not change. Handles and snap lines appear on the wall only while *Edit on the wall* is on. Signal and live are the only colours (D8); say trouble with words and an icon.

**Owner decision.** none of D1 to D14 binds it.

**Split when taken.** 1. Side handles. 2. Snapping. 3. Arrow keys: agree with `editor-arrows-move-what-you-clicked`, which owns arrows after a click on the canvas.

## Docs & ADRs to update

- `docs/design/whole-room.md` and `docs/reference/shortcuts.md`.
- `CHANGELOG.md` and the 0.16.1 notes (`docs/reference/whats-new/0-16.md`, D5) if a person would notice.
- ADR: none expected unless the change alters a file format or a protocol.
