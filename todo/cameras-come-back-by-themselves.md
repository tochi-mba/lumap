---
id: cameras-come-back-by-themselves
title: A frozen or silent camera comes back by itself, and nobody trusts it meanwhile
status: open
priority: 1
area: camera
files: [crates/lumap-sources/src/camera_hub/mod.rs, crates/lumap-app/src/editor/live.rs, crates/lumap-app/src/editor/live_camera.rs, crates/lumap-session/src/vision.rs, crates/lumap-core/src/presence.rs, crates/lumap-app/src/editor/panels/scan/preflight.rs, crates/lumap-app/src/editor/lab/progress.rs, crates/lumap-sources/src/camera_hub/frozen.rs, crates/lumap-sources/src/camera_hub/dark.rs, crates/lumap-sources/src/live_input/camera/reopen.rs]
depends: []
added: 2026-12-15
---
Build this first of the camera tasks: every other one asks 'can this camera be trusted now?' and
this gives the answer.

What is wrong: **A frozen phone makes lumap darken the room on the people in it.** Seen in the
code.
- *You meet:* friends are in the room, the phone's picture sticks, and after 3 minutes the scene
  dims, after 15 it goes black, the "room is empty" rules fire and your own change is undone with
  "Nobody in the room".
- *Evidence:* `lumap-app/src/editor/live_camera.rs:28-31` promises the opposite, but
  `presence_reading` only asks whether a report is under 3 s old. A frozen phone webcam keeps
  sending the *same* picture as new ones, so `lumap-session/src/vision.rs:354-395` makes a fresh
  report of "no motion" each time. Times are in `lumap-core/src/presence.rs:47-54`.
  `live.rs:watch_vision` never asks `CameraHub::is_frozen`, which knows.
- *Fix:* a camera that is not "seeing" gives no reading. `one-honest-camera-light` and this task.

What is wrong: **A camera that freezes or stops sending never comes back by itself.** Seen in the
code.
- *You meet:* the known fault of your rig. You have to find *Retry camera*.
- *Evidence:* `CameraHub::restart` is called from one button (`preflight.rs:197`) and one lab path
  (`lab/progress.rs:352`). If pictures simply stop arriving, nothing notices: `frozen.rs:20` and
  `dark.rs` act only on *new* pictures, and `camera_hub/mod.rs:56-69` goes on saying "On".

The plan: Cameras that come back by themselves.

**What:** lumap notices a stuck or silent camera, restarts it, and tells every feature to stop
trusting it meanwhile.
**Why you would notice:** a phone that hiccups is back in seconds and the room does not go dark.
**How:** in `CameraHub::tick`, check the time of the last *different* picture. No new picture for
3 s is `Stalled`; the same picture for 3 s *and* 30 pictures is `Frozen`. Restart then, and again
after 8, 16, up to 60 s. Never for an action camera that gives one picture per power-on.
`CameraHub::seeing(key)` is asked by `watch_vision` (no reading when false), the scan and the
recorder.
**Files:** `camera_hub/mod.rs`, `frozen.rs`, `dark.rs`, `reopen.rs`, `live.rs`, `live_camera.rs`.
**Needs:** nothing.
**Risk and fallback:** a truly still dark room could look frozen. Compare a little noise as well
as equality, and if a restart brings the same picture back, stop calling it frozen.
**Done when:** with a fake camera that repeats one picture, presence says *Manual only* and the
stream restarts within 5 s; with one that goes silent, the same.
**Size:** small to medium. **Value** 5. **Sure** 5.

Read from the code on 2026-12-15, before the camera worker's changes were merged, and not run on
the rig: line numbers may have moved. The sums for the patchwork come from a made-up model, not
from real pictures.
