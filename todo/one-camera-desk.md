---
id: one-camera-desk
title: Each camera does its own job: the desk draws, the wall watches, Busy lets go
status: open
priority: 2
area: camera
files: [crates/lumap-app/src/editor/live_camera.rs, crates/lumap-app/src/editor/live_gamepad.rs, crates/lumap-app/src/editor/panels/scan/preflight.rs, crates/lumap-app/src/editor/panels/steps/rig_menus.rs, crates/lumap-sources/src/camera_hub/mod.rs, crates/lumap-session/src/vision.rs, crates/lumap-sources/src/live_input/camera/source.rs, crates/lumap-vision/src/hands.rs, crates/lumap-vision/src/motion.rs, crates/lumap-app/src/editor/live.rs]
depends: [guests-see-when-the-camera-is-on]
added: 2026-12-15
---
Two audits asked for the same thing: one worker for each camera in use, each job sent to the right
camera, and a worker that never holds up drawing. Build it once. It also holds what is left of
camera-busy-by-slot-id-closes-the-camera if that is still open.

What is wrong: **One camera is picked for all tracking, so hand drawing at a desk blinds the
wall.** Seen in the code.
- *You meet:* with a desk camera for drawing, people's shadows on the wall, zones and presence are
  all read from the desk. Presence then decides the room is empty when nobody sits at the desk.
- *Evidence:* `live.rs:672-676` chooses a single `vision_device`; lines 734-741 ask it for
  everything. `shadow_inputs` (`live_camera.rs:162-203`) hands over the wall's scan without asking
  which camera made it; `vision.rs:397` compares only the picture size.

What is wrong: **"Busy: lend the camera to another app" does not let go of it** while presence,
zones, a game, the companion, a room effect or Camera content is on. Seen in the code.
- *Evidence:* `live_gamepad.rs:286-291` closes the hub; in the same frame `watch_vision` opens it
  again (no busy check, `live.rs:712-716`), as do the card's own preview and the pre-flight
  (`preflight.rs:247-249`). Camera content has its own opener.

What is wrong: **lumap has two answers to "which is the show's camera".** Seen in the code.
- *You meet:* you give a second camera the role *Main*: it is scanned and filmed, while the card
  shows and watches the old one.
- *Evidence:* `live.rs:195-220` prefers the slot with role Main; `watch_vision`, the card
  (`camera.rs:89`), the menu (`rig_menus.rs:198`) and the pre-flight (`preflight.rs:242`) read
  `camera.device`. `CameraSetup::camera_for` was written to settle this and only tests call it.

The plan: One camera desk.

**What:** one place that knows which camera does what, and who is using each now.
**Why you would notice:** drawing at the desk no longer blinds the wall, **Busy** really lets go,
and the card says "Used by: people tracking, recording".
**How:** all code asks `CameraSetup::camera_for(role)` and nothing reads `camera.device` directly
(a test greps for it). `watch_vision` becomes one worker for each camera in use: hands from
Drawing, shadows and light from the camera that made that projector's scan, presence from a
**People** camera if there is one, else Main. `CameraHub::ensure` takes a `User` (Scan, Tracking,
Recording, Preview, Content); the hub keeps the list, and refuses everybody for a camera marked
busy. A scan has first call; tracking waits; recording shares.
**Files:** `live.rs`, `live_camera.rs`, `live_gamepad.rs`, `camera_hub/mod.rs`,
`session/vision.rs`, `camera/source.rs`, `camera.rs`, `rig_menus.rs`, `preflight.rs`, `room.rs`.
**Needs:** nothing.
**Risk and fallback:** two workers cost more on a slow laptop, so presence alone reads a
quarter-size picture 5 times a second.
**Done when:** a test with a desk camera and a wall camera gets shadows from the wall and hands
from the desk; a test with presence on sees the camera closed within a frame of **Busy**.
**Size:** medium. **Value** 4. **Sure** 4.

What is wrong: **The drawing thread waits for the vision worker. Seen in the code; how long is not
measured.**
- `Vision::drop` joins the thread (`session/vision.rs:242-248`) from the frame loop, so the app
  stops until the worker finishes its picture.
- `HandRunner::new` loads and prepares both hand models at every start (`vision.rs:347`), even for
  a torch or presence. A phone that drops and comes back starts a new worker each time.

The plan: The worker gets out of the way.

**What:** Looking at people never holds up drawing, starts fast, and uses the right camera for
each job.
**Why the user would notice:** No hitch when a phone drops out. Zones stay on the wall while you
draw at the desk.
**How:** Never join on the drawing thread: raise the stop flag and hand the thread to a small
collector. Load each model the first time it is wanted, once for the whole app, and keep it
shared. One worker per camera in use, with each wish sent to its own camera: the desk webcam gets
hands for drawing, the wall camera the rest. Limit each job: zones and presence 10 a second on a
picture 160 wide, hands as fast as they come, people 2 a second. `motion.rs: zone` tests every
pixel of 1280x720 against the outline each time; keep a mask per zone instead. Turn on `tract`'s
thread pool with half the cores, and only if measuring shows it helps. Publish the time each job
takes.
**Files:** `session/vision.rs`; `vision/hands.rs`; `vision/motion.rs`; `app/editor/live.rs`.
**Needs:** nothing. Several cameras on the same wall are a task of their own.
**Risk and fallback:** Two workers use more processor: the second exists only while somebody draws
at the desk.
**Done when:** A test drops a worker stuck in a slow job and the call returns within 5 ms; with a
desk webcam drawing, a zone still reads the wall camera; starting for a torch loads no hand model.
**Size:** medium. **Value:** 3. **Sure:** 4.

Read from the code on 2026-12-15, before the camera worker's changes were merged, and not run on
the rig: line numbers may have moved. The sums for the patchwork come from a made-up model, not
from real pictures. Paths: `core`, `session`, `app`, `sources`, `vision` stand for
crates/lumap-core/src and so on. Read from the code on 2026-12-15, not run: line numbers may have
moved.
