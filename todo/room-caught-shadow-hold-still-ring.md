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

## Checked against the bar (2026-12-22)

What is wanted, in plain words: effects that take a person's shadow (the planned "Keep your
shadow", `todo/room-keep-your-shadow.md`, and the planned game "Hold that shape",
`todo/game-hold-that-shape.md`; neither is in the code yet) show a ring that closes while the person holds
still. Today the ring could only run on a clock, because the number that says how still the
pose is never leaves the catcher. Publish it, so the ring closes as the person really settles
and opens again when they move.

Where it lives (seen by grep, 2026-12-22): `ShadowCatcher` in
`crates/lumap-vision/src/shadow.rs` (253) with `stability()` at 302; the session side is
`crates/lumap-session/src/vision_catch.rs`; what effects are told is `Seen` in
`crates/lumap-session/src/vision.rs` (179: camera, spot, zones, staying, presence, shadows).

UI/UX: nothing to press. What a person sees, once an effect uses it: the ring closes smoothly
as they hold still, backs off when they move, and never jumps; with a camera that is seconds
late the ring must still read as steady, so smooth the number over about half a second before
drawing from it. No number or word is shown. Nothing changes until an effect draws from it,
so this task alone changes nothing on the wall.

Done looks like: the task's session test (the number rises to 1 as a shape holds still through
the fake camera, and falls when it moves), and a test that with no camera the number is absent,
not 0, so an effect can fall back to its clock.

Size: one change. `room-keep-your-shadow` and `game-hold-that-shape` use it.

## Docs & ADRs to update

- The page under docs/ that describes it, docs/terms.json for new names, CHANGELOG.md.
