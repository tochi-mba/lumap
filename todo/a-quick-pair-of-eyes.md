---
id: a-quick-pair-of-eyes
title: lumap says what the webcam you already own would change here, and sets it up
status: open
priority: 2
area: camera
files: [crates/lumap-app/src/editor/panels/steps/camera_slots.rs, crates/lumap-app/src/editor/panels/scan/place_by_light.rs]
depends: [aim-a-camera-by-the-wall]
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
**Needs:** `every-camera-earns-its-say` (not on the list: done or renamed). **Risk and fallback:** Nagging: once for each show, *Not
now* is remembered.
**Done when:** a test: a 1.6 s camera, an unused webcam and hand painting give the sentence once.
**Size:** small. **Value** 4. **Sure** 4.

Paths: `app/`, `session/`, `vision/`, `core/`, `sources/` stand for crates/lumap-app/src/ and so
on. Read from the code on 2026-12-15. The numbers come from a drawn room in a script (a flat wall,
a projector 3 m away, people made of ellipsoids), not from the rig. The table of every situation
and the sums behind this are in docs/plans/people-and-cameras.md.

Review 2026-12-22 (detail and UI/UX added; nothing above was changed):

Where it lives (checked by grep): the camera rows are
`crates/lumap-app/src/editor/panels/steps/camera_slots.rs`; *Place by light* is
`panels/scan/place_by_light.rs`; the aiming view this opens is already in the app (*Aim it*
in `panels/steps/camera_aim.rs`, see the note on `aim-a-camera-by-the-wall`).
`every-camera-earns-its-say` is no longer on the list (done or renamed). No sentence about a
quicker second camera was found by grep for "webcam" or "quicker" in `camera_slots.rs`.

Done looks like, added: the pure function (delay, unused cameras, what is held back) has unit
tests for: no unused camera (says nothing), the phone is already quick (says nothing), *Not
now* pressed (says nothing again in this show). A UI test in `ui_tests/camera_tests.rs` with
a fake 1.6 s camera and a fake unused webcam sees the sentence once on the Camera card,
presses *Try it* and lands in the aiming view; a second run after *Not now* does not see it.

UI/UX:
- Where: one quiet line with two buttons on the **Camera** card in Rig, under the camera it
  is about. Never a pop-up, never during a show, never while a scan runs.
- Words: the sentence in the task, then *Try it* and *Not now*. No numbers in the sentence
  for a beginner; the numbers go in the hover text and in the result line ("Delay 1.6 s to
  0.1 s").
- "about ten times quicker" must be measured for this computer before it is said. If the
  webcam's delay is not known yet, say "is usually much quicker".
- Failure: the webcam turns out no quicker or sees less than half the wall: say so ("It did
  not help here: it sees 30 % of the wall") and offer *Take it out again*, one click, one
  undo.
- The projector advice ("Your projector is low...") is shown once for each show, has *Got
  it*, and never comes back after that.
- A camera lumap may not use (consent not given) is never offered: the line then reads "A
  second camera would help. Allow one under Camera."
- Accessible names: the two buttons carry the camera's name ("Try it: Laptop webcam").
- Docs: `docs/rig/several-cameras.md`; CHANGELOG.

Size: small, one change, once *Aim it* is confirmed on the rig.

## Docs & ADRs to update

- User documentation pages:
  - `docs/plans/people-and-cameras.md` -- already named in task; update behavior and examples to match final code.
  - `docs/rig/action-camera.md` -- wireless / Wi-Fi camera setup, gateway probing, password join, and Generalplus scope.
  - `docs/rig/several-cameras.md` -- multi-camera chooser wording and camera role notes.
  - `docs/rig/scan.md` -- room scan workflow, aiming, and user recovery prompts.
  - `docs/rig/scan-details.md` -- scan internals, depth/lens estimation, and diagnostics.
- UI copy, glossary & docs validation:
  - `docs/terms.json` & `docs/ordinary-names.txt` -- register any new user-facing labels, buttons, or glossary concepts.
  - Rebuild `site/` (`cargo xtask docs`) and run `cargo xtask check-docs` + `cargo xtask check-site-docs` before finishing.
- Architecture Decision Record (ADR / Plans): None expected unless a non-obvious architectural, schema, or protocol trade-off arises during implementation (see docs/adr/README.md).
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-17.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
