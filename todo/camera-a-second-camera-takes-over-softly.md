---
id: camera-a-second-camera-takes-over-softly
title: When the main camera is lost, a second scanned camera takes over, and the person sees it
status: open
priority: 2
area: camera
files: [crates/lumap-session/src/eyes/handover.rs, crates/lumap-app/src/editor/moved_handover.rs, crates/lumap-app/src/editor/panels/camera_pill.rs, docs/rig/several-cameras.md]
depends: []
added: 2026-12-22
---
Split out of a grab-bag to-do on 2026-12-22; checked by reading the code then, nothing was run.

**What is true today** (read from the code on 2026-12-22). A handover was there already when this was written, against what it first said: `crates/lumap-app/src/editor/moved.rs` started a second worker on a scanned *Second view* camera when the main one was nudged in a live show, and said so in the status line. It did not ask the trust table, did not notice an unplugged or frozen camera, needed the second camera to be on already, and the pointer jumped. The change in `docs/plans/untested/camera-a-second-camera-takes-over-softly.md` is written for those four (`eyes/handover.rs`, `moved_handover.rs`), and is not built or run.

**What is left.**
1. Prove the written part, then a rig check: knock the main camera, unplug it, put it back.
2. The words where the person looks in a live show: the camera pill and the live view (`panels/camera_pill.rs`, `panels/show_mode.rs`), with a way to act on it. Scanning again lights the wall, so it is offered only after the show.
3. The same line on the phone, where it shows cameras (`crates/lumap-control`).
4. The *Camera on* list gives the second camera the main one's uses (zones, the game, the companion), though it only moves the pointer, and none at all when only a rule asks for hands. It needs a use of its own in `camera_hub/users.rs` and `editor/camera_use.rs`.
5. Hand paint, signs and games go over too. `editor/live.rs` hands the room the main camera's report only; this belongs to `one-room-many-eyes`, so agree with whoever holds it.

**UI/UX.** The camera pill says it: "Hands now through <second camera>: the main one moved." with a way to *Put it back* or scan again. The pill's text is its accessible name. The phone shows the same line where it shows cameras. On the wall the pointer fades from one place to the other over a second, with no words. Signal and live are the only colours (D8); say trouble with words and an icon.

**Owner decision.** D1: a camera that guards the beam is not taken for hands if that stops it guarding.

## Docs & ADRs to update

- `docs/rig/several-cameras.md`; the card use-phone-camera-and-borrow-colour.
- `CHANGELOG.md` and the 0.17 notes (`docs/reference/whats-new/0-17.md`, D5) if a person would notice.
- ADR: none expected unless the change alters a file format or a protocol.

Note (2026-12-22, crew4-camera-a-second-camera-takes-over-softly): Written 2026-12-22, not built or run: see docs/plans/untested/camera-a-second-camera-takes-over-softly.md
