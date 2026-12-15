---
id: a-quick-pair-of-eyes
title: lumap says what the webcam you already own would change here, and sets it up
status: open
priority: 2
area: camera
files: [crates/lumap-app/src/editor/panels/steps/camera_slots.rs, crates/lumap-app/src/editor/panels/scan/place_by_light.rs]
depends: [every-camera-earns-its-say, aim-a-camera-by-the-wall]
added: 2026-12-15
---
The owner's phone was measured 1.5 to 4 seconds late. Nothing in code makes that quick; a webcam
beside it does.

The plan: A quick pair of eyes.

**What:** lumap says what a second camera would change here, and sets it up in a minute.
**Why the user would notice:** They learn that the webcam they already own fixes the lag.
**How:** when a feature is held back by the delay or by a blind spot, and an unused camera is on
the computer: "The laptop's webcam is about ten times quicker than the phone. Point it at the wall
and lumap follows hands with it." **Try it** opens the aiming view (`aim-a-camera-by-the-wall`),
then offers a quick scan with both. Afterwards it shows what was gained, measured: "Delay 1.6 s to
0.1 s. Sees 82 % of the wall. Touch works on the right half." Where to put it: at least 1 m to the
side, as *Place by light* already lights the spots that are missing. Also once, on the Rig card,
if shadows fall in the middle: "Your projector is low: people will block it. Higher or further to
the side helps more than any camera."
**Files:** `panels/steps/camera_slots.rs`, `panels/scan/place_by_light.rs`, one pure function in
`core`.
**Needs:** `every-camera-earns-its-say`. **Risk and fallback:** Nagging: once for each show, *Not
now* is remembered.
**Done when:** a test: a 1.6 s camera, an unused webcam and hand painting give the sentence once.
**Size:** small. **Value** 4. **Sure** 4.

Paths: `app/`, `session/`, `vision/`, `core/`, `sources/` stand for crates/lumap-app/src/ and so
on. Read from the code on 2026-12-15. The numbers come from a drawn room in a script (a flat wall,
a projector 3 m away, people made of ellipsoids), not from the rig. The table of every situation
and the sums behind this are in docs/plans/people-and-cameras.md.
