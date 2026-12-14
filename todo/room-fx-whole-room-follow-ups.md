---
id: room-fx-whole-room-follow-ups
title: Whole-room effects: controllers reach the family, the manual says how, room edges keep running
status: open
priority: 3
area: scan
files: [crates/lumap-session/src/room/whole.rs, crates/lumap-session/src/room_view.rs, crates/lumap-session/src/vision.rs, docs/manual.md]
depends: []
added: 2026-12-14
---
Left over from audit-room-fx-paint-shadows-polish.

- A room effect over the whole room is one source per scanned projector (crates/lumap-session/src/room/whole.rs). The inspector edits the family as one step, but a MIDI or OSC change to /source/<id>/speed or /source/<id>/size reaches one member only, and the family then no longer reads as Whole room. Make parameter changes reach the family, or give the family one address.
- docs/manual.md does not mention the Show on list, the backlight shadow effects lay on a dark wall, or that paint with a hand needs the hand models.
- RoomViews (crates/lumap-session/src/room_view.rs) still attaches every room-edges source again whenever the show's sources are gone through; room and paint sources now keep running (Runtime::sync keeps the ones whose thread is alive).
- The spot tracker is told what a painted projector shows every 150 ms at 160 by 90. Where projector white saturates the camera a torch held over existing paint cannot be told from the paint, so the pen lifts there. Consider reading the paint source's own frame for a finer, fresher floor.

Done looks like: a fader mapped to one member of a whole-room family moves all of it (test in lumap-session); the manual covers the three points; a test shows a room-edges source surviving an unrelated reload_sources().
