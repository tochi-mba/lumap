---
id: tool-slide-the-room-home
title: Set-up tool: Slide the Room Home, after a knock, with no new scan
status: open
priority: 2
area: library
files: [crates/lumap-app/src/editor/scan/reveal.rs, crates/lumap-vision/src/placed.rs, crates/lumap-session/src/follow.rs, crates/lumap-vision/src/shift.rs, crates/lumap-app/src/editor/panels/steps/content.rs]
depends: [library-patterns-become-light-and-set-up]
added: 2026-12-15
---
Kind: tool. Goes on: the whole projector (needs a scan).

Pitch: Someone knocked the projector; lumap draws the room's own door frames and shelves in light,
and you nudge the projector until the drawing slides back on to the real ones.

The moment: The ghost of the room clicks on to the room, and every surface in the show is right
again with no new scan.

How it works: The edges the scan found are already stored in the projector's own pixels. Drawn as
they are, they lie exactly on the real edges if nothing has moved, and off to one side if it has.
Big arrows on the wall say what to do with your hands: turn left, tip down, twist. Lines that
match turn from amber to white. With a camera the arrows come from a fresh white and black photo,
repeated each time the projector stops moving; with none, you go by eye, which works. If it cannot
be got all the way back, the last few pixels go to the re-align lumap already has.

Settings: `Draw` (edges / edges and my surfaces, default both); `Line` (4 to 12 px, default 6);
`Arrows` (on/off, default on with a camera).

Built from: `ScanData::edges` and `found`; the glow in
`crates/lumap-app/src/editor/scan/reveal.rs`; `compare` and `Placed` in
`crates/lumap-vision/src/placed.rs`; the small-shift refit in
`crates/lumap-session/src/follow.rs`; the "projector moved" alert offers this first.

Hard part: The phone may have moved too, and then the arrows lie.
`crates/lumap-vision/src/shift.rs` already finds the camera's own shift; if it is unsure, drop the
arrows and keep only the drawing, which needs no camera.

Done when: a test moves a synthetic projector by 40 px and 1 degree and the arrows point the right
way for each; on the rig, a knocked projector is back within 4 px in under a minute.

Size: medium. Wow: 4.
