---
id: every-feature-asks-the-camera-first
title: Shadows, touch, recording and the rest do the right thing when the camera does not see the wall
status: open
priority: 2
area: camera
files: [crates/lumap-app/src/editor/live_camera.rs, crates/lumap-app/src/editor/record/app.rs, crates/lumap-session/src/scan/extra_cams.rs, crates/lumap-session/src/scan/placement.rs]
depends: []
added: 2026-12-15
---

Third part of the owner's request: one question for everybody, `Editor::sees_wall(key)`, and one
rule for each feature. Nothing but a scan ever stops working because of it; the rest say what they
cannot do and carry on.

What each feature does when the check has failed.

| Feature | Camera must see the wall? | When it does not |
|---|---|---|
| Scan, quick check, re-align, close-ups | Yes | Opens the aiming view first and goes on by itself once it sees the wall. A fresh **Sees all of it** skips the check. **Sees part of it** offers **Scan what it sees**. |
| Extra cameras in a scan | Yes | Says so *before* the stripes: "Side camera does not see the wall: **Aim it** or **Scan without it**". |
| Place by light | Yes | Becomes the same aiming view; the squares to reach are those the main camera misses. |
| Projector position check | Yes | "Cannot check: the camera does not see the wall." Never "the projector moved". Uses the patchwork, and only after a click. |
| Shadows, light painting, touch on the wall | Yes, and the scan must be this camera's | The effect rests as if nobody were there. One line on its card: "Paused: the camera does not see the wall". Never a wall full of false shadows. |
| Finding a controller | Only to say *where on the wall* | Still finds it in the camera's picture, says "seen by the camera, not on the wall", and waits by the measured delay. |
| Game pointer by hand or light | Better with it | Uses the share of the camera's width, as today with no scan. |
| Presence | No | Works on. Where the camera does see the wall, the answer tells `what-the-camera-should-see` which part of the picture is projected, also without a scan. |
| Zones | No | Work on. A zone drawn on the projection shows "Not checked". |
| Hand drawing at a desk | No | Never mentioned. |
| Recording | No | Never blocked. Before: "This camera does not see the projection: the film will show the room" with **Aim it** and **Film anyway**. The crop to the projection is left off. |
| Room brightness | Yes | Uses the last good reading, never the desk's. |
| Companion | To follow on the wall | Wanders by itself, as with no camera. |

What is wrong: **"Place by light" counts a warm lamp as the projector's patches.** Seen in the
code: `scan/placement.rs:29-44` accepts any pixel with green 110 or more, 60 above blue, and red
at least as high as blue. A lamp at 255/190/110 passes.

What is wrong: **The desk camera can set the room's brightness.** Seen in the code:
`live.rs:756-763` uses `camera.current()`, whichever camera happens to be first.

What is wrong: **The film is cut to where a *different* camera saw the projection.** Seen in the
code: `record/app.rs:290-313` takes every scan's box whatever camera made it. Only movement of the
main camera is corrected.

**Done when.** One test for each row of the table, with a camera whose answer is *Does not see
it*: the feature does what the table says, its card shows the line, and after the answer turns to
*Sees all of it* it goes on without a click. A test greps that no feature decides for itself.

**Size:** medium. **Value:** 4. **Sure:** 5.

Read from the code on 2026-12-15, before the camera worker's changes were merged, and not run on
the rig: line numbers may have moved. The sums for the patchwork come from a made-up model, not
from real pictures.

Added 2026-12-22 (to-do review).

Checked against the code today, so nobody builds what is there: `sees_wall(key)` exists in
`crates/lumap-session/src/sighting.rs` (with the `Sees` enum); the app has `crates/lumap-app/src/editor/sees.rs`, `panels/steps/sees.rs`
and `panels/steps/camera_aim.rs` ("Aim it"), tested by `crates/lumap-app/src/editor/ui_tests/sees_tests.rs` and
`scan_first_tests.rs`; the recorder already has the reason `NotWall` ("The camera does not
see the wall, so a film would not show the show", `crates/lumap-sources/src/recorder/trouble.rs`).
Not found by grep in `crates/lumap-app/src/editor`: the buttons "Film anyway", "Scan without it" and "Scan what it
sees", and the card line "Paused: the camera does not see the wall". `crates/lumap-session/src/scan/placement.rs`
still judges by "clearly green"; `crates/lumap-app/src/editor/live.rs` still calls `self.camera.current()`. So first
go down the table and tick what is done; what is left is the task.

UI/UX (the table is the design; these are the rules around it):
- One sentence everywhere, the same words: "the camera does not see the wall". Never "the
  projector moved" when that is not known.
- Every such line has its next step as a button beside it: "Aim it", and where it fits a
  way on ("Scan without it", "Film anyway", "Scan what it sees").
- Nothing but a scan is ever blocked. An effect that rests says so on its own card in Design
  or Ambient, in words, not by greying alone, and goes on by itself when the camera sees the
  wall again, with no click.
- "Aim it" does nothing during a blackout or in a show without a projector and says why (it
  does today: keep that).
- During a show none of these lines may reach the projector; they are in the editor and on
  the phone's camera tab only.
- Each button and line has an accessible name; the state is told in words for screen readers.
- Guide: one table in `docs/rig/camera-check.md` ("what each feature does when the camera
  does not see the wall"), linked from recording, scan and alignment; a `CHANGELOG.md` line.

Split when taken, if more than a few rows are still open:
1. Scan, extra cameras, place by light (and its green test), projector position check.
2. Shadows, light painting, touch, the game pointer, finding a controller, the companion.
3. Recording (the crop taken from this camera's scan only) and room brightness (the main
   camera, never whichever is first).
Each with its row's test and the grep test that no feature decides for itself.

## Docs & ADRs to update

- User documentation pages:
  - `docs/rig/several-cameras.md` -- multi-camera calibration, walkaround, or audience-view behavior.
  - `docs/rig/scan.md` -- room scan workflow, aiming, and user recovery prompts.
  - `docs/rig/alignment.md` -- alignment check and post-bump realignment behavior.
  - `docs/perform/recording.md` -- show recording, camera lag sync, and takes.
- UI copy, glossary & docs validation:
  - `docs/terms.json` & `docs/ordinary-names.txt` -- register any new user-facing labels, buttons, or glossary concepts.
  - Rebuild `site/` (`cargo xtask docs`) and run `cargo xtask check-docs` + `cargo xtask check-site-docs` before finishing.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-every-feature-asks-the-camera-first.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` (under 0.16.1) -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
