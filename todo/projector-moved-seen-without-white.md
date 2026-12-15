---
id: projector-moved-seen-without-white
title: A moved projector is noticed from the scene already on the wall, with no white flash
status: open
priority: 2
area: ambient
files: [crates/lumap-vision/src/shadow.rs, crates/lumap-vision/src/follow.rs, crates/lumap-session/src/follow.rs, crates/lumap-app/src/editor/follow_run.rs, crates/lumap-session/src/state/ambient_presence.rs, crates/lumap-core/src/presence.rs]
depends: [position-check-stops-flashing-the-room, what-the-camera-should-see]
added: 2026-12-15
---
The plan: A position check nobody sees.

**What:** Notice that the projector moved by looking at the scene already on the wall, not by a
white flash.
**Why the user would notice:** The flashing stops, and lumap still says when the projector was
knocked.
**How:** lumap knows what it projects and, from the scan, where each projector pixel lands in the
camera. Every few minutes, when the picture is bright and still, average 8 camera frames and
compare the projected edges with where they should be (`vision/shadow.rs:expected` already makes
the expected picture; the shift between patches is what `vision/follow.rs` already reports). Three
results in a row beyond a few pixels ask for a proper check. The white check stays for good
moments only: on going live, when the person presses *Check now*, or after three such results, and
always through the gate (2). While the camera is busy, presence pauses.
**Files:** `session/follow.rs`; `app/editor/follow_run.rs`; `vision/follow.rs`;
`session/state/ambient_presence.rs`; `core/presence.rs` (a paused state).
**Needs:** `night-gate-and-quiet-hours`. Work with `todo/camera-expectation-off-frame-loop.md`,
which moves the expected picture off the frame loop.
**Risk and fallback:** A plain glowing scene has no edges to match: then do nothing and say "not
checked since 18:20". Do the small half first (gate, switch, pause) and ship it alone.
**Done when:** Tests on drawn pictures shifted by 0, 5 and 30 px. A test that presence reaches
Dark with checks going on. Visible: no white flash in an hour of ambient.
**Size:** small for the first half, medium for the rest. **Value:** 5. **Sure:** 5 for the first
half, 3 for the silent one (needs the rig).

Paths: `core`, `session`, `app`, `sources`, `vision` stand for crates/lumap-core/src and so on;
`state/` is crates/lumap-session/src/state/. Read from the code on 2026-12-15, not run: line
numbers may have moved.
