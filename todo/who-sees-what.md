---
id: who-sees-what
title: A live map of the room: what each camera sees, who is followed, where nobody looks
status: open
priority: 2
area: ui
files: [crates/lumap-app/src/editor/panels/steps/map_views.rs, crates/lumap-app/src/editor/panels/steps/camera_slots.rs]
depends: []
added: 2026-12-15
---

The half that shows which camera sees which part of the wall needs only the scan and can be built
at once; people join when one-room-many-eyes exists.

The plan: The room map.

**What:** A live picture of the room: what each camera sees, who is followed by which, and where
nobody looks.
**Why the user would notice:** "Why did it not see me?" has an answer you can see.
**How:** in *Design*, *View: Whole room* gets a switch **Who sees what**; the same small map sits
on the Camera card. See "The ideal screen". Drawn over the wall photo with the outline of the
projection: each camera's part as fine lines in its own direction (not its own colour), spots no
camera sees plain grey with the words, people as numbered dots: full = seen, ring = guessed. Built
from `map_views::aux_only_hatch_boxes` grown to "which cameras", 16 x 9 boxes, worked out once per
scan.
**Files:** `panels/steps/map_views.rs`, `room_canvas.rs`, `panels/steps/camera_slots.rs`, new
`panels/steps/who_sees.rs`.
**Needs:** `every-camera-earns-its-say` for the words; `one-room-many-eyes` for people. The
coverage half needs neither and can be built now.
**Risk and fallback:** Busy with three cameras: point at one camera's name to see only its part.
**Done when:** UI tests read "Left third: no camera sees this" and "Person 1, seen by the webcam";
with one camera the map shows one part and one line.
**Size:** medium. **Value** 5. **Sure** 4.

The ideal screen.

*Rig > Camera*, under the camera rows. One accent colour; camera parts differ by the direction of
their lines and by name.

```
WHO SEES WHAT                                                     [x] Live
+---------------------------------------------------------------+
| / / / / / / / / / /X X X X X X X X X X\ \ \ \ \ \ \:::::::::::|   / /  Phone, 1.6 s behind
| / / / / / / / / / /X X X X (2) X X X X\ \ \ \ \ \ \:::::::::::|   \ \  Laptop webcam, 0.1 s
| / / / /( ) / / / / X X X X X X X X X X\ \ \ \ \ \ \: nobody  :|   X X  both
| / / / / 1 / / / / /X X X X X X X X X X\ \ \ \ \ \ \: looks   :|   :::  no camera
+-----------------------------------------------------: here ---+

 1  Somebody, left.    Seen by the phone, 1.6 s ago.
 2  A hand, middle.    Followed by the webcam.  On the wall.
 The right end is seen by no camera: hands and shadows do nothing there.   [ Show me where to put one ]
```

- **One camera, nothing wrong:** one line. "The phone sees all of the wall. It is 1.6 s behind:
  good for knowing who is there, too late to follow a hand." **Try the webcam**.
- **No scan:** "lumap does not know the wall yet. Scan once, and every camera can follow people on
  it." **Scan the room**.
- **A camera was moved:** "The laptop webcam was moved. The phone has taken over; following is 1.6
  s behind now." **Check it**.
- **Somebody in the beam:** the dot sits on the projection and the Light line says "Somebody is in
  the light. Dimmed there."
- **Live show:** only the pill *2 cameras, 1 person*; nothing on the wall. The same words on the
  phone remote.
- **Narrow window:** the map first, words under it, camera names above each other.
- **Keyboard and screen reader:** the map has a list version, the lines above, read when they
  change and at most every 3 s: "Person 1, left, seen by the phone". Tab goes through cameras;
  choosing one shows only its part. Numbers and full or empty dots carry the meaning, never colour
  alone.

Words to use: *sees*, *no camera sees this*, *has taken over*, *1.6 s behind*, *guessing*. Never:
occlusion, track, calibration, confidence, lag.

Paths: `app/`, `session/`, `vision/`, `core/`, `sources/` stand for crates/lumap-app/src/ and so
on. Read from the code on 2026-12-15. The numbers come from a drawn room in a script (a flat wall,
a projector 3 m away, people made of ellipsoids), not from the rig. The table of every situation
and the sums behind this are in docs/plans/people-and-cameras.md.

## Docs & ADRs to update

- User documentation pages:
  - `docs/plans/people-and-cameras.md` -- already named in task; update behavior and examples to match final code.
  - `docs/rig/action-camera.md` -- wireless / Wi-Fi camera setup, gateway probing, password join, and Generalplus scope.
  - `docs/rig/several-cameras.md` -- multi-camera chooser wording and camera role notes.
  - `docs/rig/camera.md` -- camera selection, orientation, and health readouts.
- UI copy, glossary & docs validation:
  - `docs/terms.json` & `docs/ordinary-names.txt` -- register any new user-facing labels, buttons, or glossary concepts.
  - Rebuild `site/` (`cargo xtask docs`) and run `cargo xtask check-docs` + `cargo xtask check-site-docs` before finishing.
- Architecture Decision Record (ADR / Plans): None expected unless a non-obvious architectural, schema, or protocol trade-off arises during implementation (see docs/adr/README.md).
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
