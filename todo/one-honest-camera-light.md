---
id: one-honest-camera-light
title: Every camera has one light with the real reason and one button that helps
status: open
priority: 1
area: camera
files: [crates/lumap-app/src/editor/panels/scan/preflight.rs, crates/lumap-sources/src/camera_hub/dark.rs, crates/lumap-sources/src/live_input/camera/ffmpeg.rs, crates/lumap-sources/src/live_input/camera/parse.rs, crates/lumap-app/src/editor/panels/steps/bus.rs, crates/lumap-session/src/state/live_checks.rs, crates/lumap-sources/src/camera_hub/mod.rs, crates/lumap-sources/src/camera_hub/frozen.rs, crates/lumap-app/src/editor/panels/steps/camera_slots.rs]
depends: [cameras-come-back-by-themselves]
added: 2026-12-15
---
The screen below shows the Camera card and the Recording card as they should end up; this task
builds the pill and its words, the other camera and recording tasks fill in the rest.

What is wrong: **A locked phone is blamed on Zoom, and a camera held by Zoom is blamed on the
phone.** Seen in the code.
- *You meet:* the phone's screen locks; lumap says "Camera is busy in another app. Close Zoom,
  OBS, Teams". When Zoom really has the webcam, lumap says to wake the phone.
- *Evidence:* `lumap-app/src/editor/panels/scan/preflight.rs:71-90` looks for the letters "locked"
  in the error. lumap's own two phone messages both contain "un**locked**"
  (`camera_hub/dark.rs:22-24`, `live_input/camera/ffmpeg.rs:28-29`). The message for a busy webcam
  (`camera/parse.rs:39-45`) contains "phone", so it lands in the Wi-Fi branch (lines 91-112). The
  tests (`preflight.rs:384-400`) use sentences that no part of lumap says.
- *Fix:* the hub gives a named reason, never a sentence to be searched.

What is wrong: **The main camera's pill shows any camera's trouble, and Retry then restarts the
healthy one.** Seen in the code: `camera.rs:141` and `bus.rs:363` use `hub.status()`, the worst of
all cameras. Use `status_for`. (The camera row is being built now: this line is for that worker.)

What is wrong: **Go-live checks cameras only when there are two or more.** Seen in the code:
`live_checks.rs:197-201`.

Only suspected:
- The projection's own moving light counts as people moving (already
  `what-the-camera-should-see`). That task does not mention a *frozen* camera,
  `cameras-come-back-by-themselves` above: it should be done with it.
- A still, dark room on a compressed phone stream could be called frozen: 30 equal pictures are 1
  s.
- Some USB webcams may give about 10 pictures a second at 720p, because lumap does not ask for
  MJPEG.

The plan: One honest camera light.

**What:** one pill for each camera with a reason, one sentence and one button, the same wherever a
camera is mentioned.
**Why you would notice:** it says "Your phone is locked. Unlock it." when the phone is locked.
**How:** `camera_hub` gives `Health { state, reason, since }` with reasons as names: `Starting,
Good, Late(ms), Frozen, Stalled, Black, PhonePaused, HeldByAnotherApp, Gone, NotAllowed,
NoAnswer`. `parse.rs` and `dark.rs` choose the reason where the fact is known. One table turns a
reason into words and a button. The letter-searching in `preflight.rs:71-112` goes. Shown order:
health first, then `camera-proves-it-sees-the-wall`'s answer.
**Files:** `camera_hub/mod.rs`, `dark.rs`, `frozen.rs`, `camera/parse.rs`, `ffmpeg.rs`,
`preflight.rs`, `camera.rs`, `camera_slots.rs`, `bus.rs`, `live_checks.rs`.
**Needs:** nothing. The action camera's "take the battery out" is
there already (`CameraStatus::NeedsRestart`, `needs_restart`, `out_of_reach`): give each a reason here.
**Risk and fallback:** an unknown error keeps its own words under "The camera would not start".
**Done when:** a test takes every message lumap really makes and checks the reason; locking the
phone says so; go-live lists the one camera too.
**Size:** medium. **Value** 5. **Sure** 5.

The ideal screen.

The Camera card in Rig. One signal button at a time: the next thing to do.

```
CAMERA
+--------------------------------------+   Phone                     [Sees all of it]
|  live picture, the projection        |   1.2 s behind. Checked 2 min ago.
|  outlined in signal                  |   Looks at: (The wall v)
|                                      |   Used by: people tracking
+--------------------------------------+   Check it   Turn   ...
Desk webcam                                                            [Watches the desk]
+ Add a camera      Use my phone
```

When something is wrong, the same place says one sentence and shows one button:

```
   Phone                     [Does not see it]
   The picture is fine, but the projector's light is not in it.
   [ Aim it ]   It is not meant to
```

While aiming, the wall (large, readable from the camera):

```
+---------------------------------------------+
|  ( )   ( )    o     o     o     o           |     o  seen by the camera (signal)
|  ( )   ( )    o     o     o     o           |    ( ) not yet
|         <---   TURN IT LEFT                 |
|  ( )   ( )    o     o     o     o           |
+---------------------------------------------+
```

The Recording card in Perform:

```
RECORDING                                         About 9 hours fit
[ Record ]   [ ] Record every show   [ ] Keep the last minute
Films with: Phone (good)      Sound: (The show's songs v)
+--------+ +--------+ +--------+
| 3:12   | | 41:07  | | 0:48   |    Play  Trim  Send to phone  ...
+--------+ +--------+ +--------+
 today      yesterday  Saturday      Add a film from a phone
```

- Empty: the existing empty state: "No camera yet. A phone is the easiest one." with **Use my
  phone**.
- Narrow window: the picture on top, the words under it, one column of takes.
- Screen reader: every pill is read with its camera, "Phone: sees all of it, 1.2 seconds behind".
  The aiming view speaks each change once. Colour is never the only sign: every pill has words.

Read from the code on 2026-12-15, before the camera worker's changes were merged, and not run on
the rig: line numbers may have moved. The sums for the patchwork come from a made-up model, not
from real pictures.
