---
id: walkaround-stops-the-harm
title: The walkaround can no longer replace a good scan or delete another show's photos
status: open
priority: 1
area: scan
files: [crates/lumap-app/src/editor/panels/scan/walkaround_ui.rs, crates/lumap-session/src/scan/workers.rs, crates/lumap-session/src/scan/adopt.rs, crates/lumap-session/src/scan/store.rs, crates/lumap-app/src/editor/mod.rs, crates/lumap-session/src/scan/walkaround_store.rs, crates/lumap-app/src/editor/scan/walkaround_tests.rs, crates/lumap-vision/src/walkaround.rs, docs/rig/scan.md, docs/rig/several-cameras.md]
depends: []
added: 2026-12-15
---
After the camera poses from two views are merged (crates/lumap-vision/src/stereo_pose.rs): it
changes the same files.

What is wrong: **"Scan from this spot" replaces the room's scan.** *Proved.* The button starts a
normal `Kind::Full` scan (`walkaround_ui.rs:232`). It writes into the same folder
(`scan/workers.rs`, `self.root.join(id)`), points the projector at it (`scan/adopt.rs`) and takes
the projector's only place in the store (`scan/store.rs:258`). After three spots, the found
surfaces, the photo in Map and the picture that "has the camera moved?" compares with all come
from wherever the camera stood last, perhaps far to one side. The tooltip says only that the spot
gets its own map.

What is wrong: **Opening another show mixes the spots, then deletes that show's.** *Proved.* The
walkaround's memory is made once, when lumap starts (`editor/mod.rs:336`). `load_saved` takes a
show's spots only when the list is empty (`walkaround_ui.rs:205`). So after show A, show B keeps
A's spots on screen. The next photo saves A's list into B's folder, and `walkaround_store::save`
removes every folder that is not in the list (`walkaround_store.rs:33-39`). B's spots are gone or
written over, without a word.

What is wrong: **What it has to say, nobody sees.** *Proved.* The messages go into `wk.status`
(`walkaround_ui.rs:118, 153, 161, 168, 190, 268`) and no code draws it. "The camera has not moved
since the last photo", "No camera picture yet" and "Could not save the photo spots" never appear.
A refused photo looks like a dead button.

What is wrong: **Empty photos count as progress.** *Proved.* With no camera at all, **Take photo
from here** adds a spot; the test even expects it (`scan/walkaround_tests.rs:31`). Press it three
times and it says "3 photos taken - enough for a good 3D view". Real photos from new places are
nearly as bad: they carry no map until a scan is made there, yet count the same
(`walkaround_ui.rs:47, 99`).

What is wrong: **It can wait for ever.** *Proved.* If the scan from a spot is stopped or fails,
"Waiting for the scan from spot-2..." stays, with no way out (`walkaround_ui.rs:216`). Any later
scan, from anywhere, is then given to that spot.

What is wrong: **Invented measurements.** *Proved.* "Camera runs 150 ms behind" is a fixed number:
no delay is ever passed in (`walkaround_ui.rs:120, 133`; `walkaround.rs:441`). "Projector
brightens the wall by N levels" compares the live picture with the old scan's black photo, and the
projector was not told to shine.

What is wrong: **Small things.** *Proved.* "Good spot" is drawn in coral, the colour for live and
for trouble (`walkaround_ui.rs:297`). The **Scan from this spot** tooltip has a hole of blank
spaces in it. A spot cannot be deleted or retaken. `docs/vision.md:146-151` says extra cameras
have no wait of their own and that photos are lost when lumap closes; `docs/multi-camera.md` says
otherwise and is right. The docs have no picture of any of this.

The plan: Stop the harm.

**What:** the repairs that should not wait for anything else.
**Why you would notice:** your good scan is never replaced behind your back, and every button
answers.
**How:**
- Give `ScanSession` a purpose: `Purpose::Room` or `Purpose::Spot(id)`. For a spot, `dispatch`
  writes to `<show>.scan/walkaround/<id>/`, and `adopt` hands the map to the spot and changes
  nothing in the show or the store.
- Forget the spots when the show's path changes, then load the new show's. Let `save` delete only
  folders whose spot was removed on purpose in this session.
- Draw `wk.status` under the buttons. No picture: no spot.
- Count only spots with a map. Call them "Spot 2", with no angle, until the solver knows it.
- End the wait when the scan ends any other way: "The scan from spot 2 was stopped. **Try
  again**".
- Remove the delay and "brightens by" numbers. Use the signal colour for "Good spot". Add
  **Remove**.
- Correct `docs/vision.md:146-151`.

**Files:** `lumap-app/src/editor/panels/scan/walkaround_ui.rs`,
`lumap-app/src/editor/scan/walkaround_tests.rs`,
`lumap-session/src/scan/{session,workers,adopt,walkaround_store}.rs`,
`lumap-vision/src/walkaround.rs`, `docs/vision.md`.
**Needs:** the `todos/vision-remote` branch merged first; it touches the same files.
**Risk and fallback:** small; it only removes behaviour nobody wants.
**Done when:** tests show: after a spot scan, the show's scan folder, photo and found surfaces are
unchanged; open show A, then show B, take a photo, and B's old spots are still on disk; with no
camera the list stays empty and the card says why; a cancelled scan ends the wait.
**Size:** small. **Value** 4. **Sure** 5.

Paths are under crates/ unless they start with docs/ or todo/. Read from the code of 0.14.0 and 11
saved scans of one room on 2026-12-15. Proved: the code can only do that. Measured: a script over
saved scans. Worked out: a made-up room, best case. Stages 1 to 8, their order and who owns what
are in docs/plans/one-scan.md.
