---
id: room-echo-line
title: New room effect: Echo line, a line drawn in the air comes back smoothed three seconds later
status: open
priority: 3
area: library
files: [crates/lumap-session/src/room/hand_pen.rs, crates/lumap-vision/src/paint/mod.rs, crates/lumap-core/src/sketchpad.rs]
depends: []
added: 2026-12-22
---
Split out of `room-slow-magic` on 2026-12-22. Draw a line in the air; three seconds later the wall draws it back in light, smoothed, with a pencil's sound from the laptop. The whole stroke is known by then, so it can be made perfect: no shake, no lag to see.

What is there to build on: `HandPen` in `crates/lumap-session/src/room/hand_pen.rs` turns a pinch into a line on a `paint::Canvas`; `smooth_catmull_rom` in `crates/lumap-core/src/sketchpad.rs` runs a curve through points (it rounds corners, it does not take a shake out); `paint::Canvas` draws strokes. No pencil sound was found.

Split it if it grows: first the line (the pen's points in, a steady stroke out, drawn over the time it took to draw), then the sound.

**The light must not come back on the hand that drew it**: the line waits while a shadow is over it, plus the time the camera is late. That part is never written first: built and read by a second agent.

Tile: "Echo line" (a wobbly line beside a smooth bright copy). Setting: *Answers after* (1 to 5 s, 3 to start with), with a parameter address; a camera later than that answers as soon as it can. The sound follows the master volume and quiet hours (`crates/lumap-session/src/state/quiet.rs`). No camera: it draws slow lines of its own.

Done: a shaky drawn stroke comes back within a set distance of the clean one it was made from, its ends where the hand began and stopped, and its corners still corners; two strokes come back in order; a stroke the camera lost half way comes back as far as it was seen; no sound at volume 0 or in quiet hours.

The same for every room effect (the tile, Undo, the palette, `RoomTuning`, the fade before the border, frame time under 8 ms, the contact sheet, `room_stage::Run` in every `Scene`) is listed in `room-slow-magic`; it holds here too.

## Docs & ADRs to update

- `docs/design/room-effects.md`: a paragraph, in plain words.
- `CHANGELOG.md`, and `docs/reference/whats-new/0-16.md` under 0.16.1, once a person can reach it.
- `docs/terms.json` if the name is a new word.
- A card in `tryout/` for the check on the wall with a late camera.
- ADR: none expected.
