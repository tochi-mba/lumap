---
id: camera-a-second-camera-takes-over-softly
title: When the main camera is lost, a second scanned camera takes over, and the person sees it
status: open
priority: 2
area: camera
files: [crates/lumap-session/src/eyes/trust.rs, docs/rig/several-cameras.md]
depends: []
added: 2026-12-22
---
Split out of a grab-bag to-do on 2026-12-22; checked by reading the code then, nothing was run.

**What is true today.** `docs/rig/several-cameras.md` promises that a scanned backup camera can take over hand tracking when the main one is nudged. `eyes/trust.rs` has the table that says what each camera may be used for (`trust`, `WallTrust`), with tests, and nothing in the app calls it; only `NudgeTracker` from that file is used. A try-out sheet (use-phone-camera-and-borrow-colour) expects a visible handover of one second.

**What a person meets.** The main camera is knocked. Hands stop working, though a second camera sees the same wall.

**Done looks like.** The app asks the trust table which camera may place hands on each projector, and changes over within a second, without a jump of what the hand holds. When the main camera is good again it goes back once, not to and fro. A test with two fake cameras nudges the first and finds the hand from the second; a rig check follows. If this is not built, the sentence in the guide and the table go.

**UI/UX.** The camera pill says it: "Hands now through <second camera>: the main one moved." with a way to *Put it back* or scan again. The pill's text is its accessible name. The phone shows the same line where it shows cameras. On the wall the pointer fades from one place to the other over a second, with no words. Signal and live are the only colours (D8); say trouble with words and an icon.

**Owner decision.** D1: a camera that guards the beam is not taken for hands if that stops it guarding.

**Split when taken.** 1. The table drives the choice. 2. The words and the fade. `one-room-many-eyes` is the bigger plan; agree with whoever holds it.

## Docs & ADRs to update

- `docs/rig/several-cameras.md`; the card use-phone-camera-and-borrow-colour.
- `CHANGELOG.md` and the 0.16.1 notes (`docs/reference/whats-new/0-16.md`, D5) if a person would notice.
- ADR: none expected unless the change alters a file format or a protocol.
