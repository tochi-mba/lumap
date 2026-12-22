---
id: who-sees-what
title: A live map of the room: what each camera sees, who is followed, where nobody looks
status: open
priority: 2
area: ui
files: [crates/lumap-app/src/editor/panels/steps/who_sees.rs, crates/lumap-app/src/editor/panels/steps/map_views.rs, crates/lumap-app/src/editor/panels/steps/camera_slots.rs]
depends: []
added: 2026-12-15
---
Why: "Why did it not see me?" gets an answer you can see. The reasoning and the table of every
situation are in docs/plans/people-and-cameras.md.

Written 2026-12-22, not built or run (docs/plans/untested/who-sees-what.md): *Who sees what* under
the camera rows in Rig (panels/steps/who_sees.rs). A map of each scanned projector's picture, 16 x 9
boxes, each camera's part in lines of its own direction, plain grey where no camera sees, the same in
words by thirds, one camera shown alone at a press, a camera more than 0.5 s behind named as too late
to follow a hand, and a sentence for no scan and for a camera the scan has nothing from.

Left, in the order to take it:

1. **Prove the part above.** Build it and run its tests; look at it with one, two and three cameras.
2. **The Whole room view.** A switch **Who sees what** in *Design*, *View: Whole room*, remembered with
   the window and not with the show, that draws the same parts over the wall photo. It takes the place
   of `aux_only_hatch_boxes` and `draw_aux_hatch` in map_views.rs, which draw one blue line a box, read
   one pixel of it, and are always on; delete them and move their test. A spot no camera sees has no
   place in a camera's picture: work it out from the flat sheet (`flat_sheet`) or leave it to the map.
   map_views.rs is at 995 of its 1000 lines, so the drawing goes in who_sees.rs. A test that nothing is
   added to any output's draw list with the switch on.
3. **What is true now, not at the scan.** A camera that stopped sending ("The phone stopped sending
   pictures 12 s ago. Its part is shown empty." with *Check it*), one that was moved ("The laptop
   webcam was moved. The phone has taken over; following is 1.6 s behind now." with *Check it*), and
   *Try the webcam* beside a camera that is too late.
4. **The wall photo under the map** on the card (`ScanData::photo` is in the projector's pixels), and
   the camera names beside the map in a wide window.
5. **People as numbered dots**, after `one-room-many-eyes`: full = seen, ring = guessed. Under the map
   a line for each, read out when it changes and at most every 3 s: "Person 1, left, seen by the
   phone"; "A hand, middle. Followed by the webcam. On the wall." In a live show only the words "2
   cameras, 1 person", there and on the phone remote. Test: "Person 1, seen by the webcam".
6. **Show me where to put one**: lights the part no camera sees, as a tool does (one click on, one
   click or Escape off, off by itself, never in a live show). It lights the wall, so it is built,
   tested and reviewed before it lands, never written first. *Place by light* does nearly this for a
   second camera: grow that instead of a second one.
7. **Somebody in the beam**: the dot on the projection and "Somebody is in the light. Dimmed there."
   Belongs to `somebody-is-in-the-light`; never written first.

Rules for all of it: one accent colour, parts differ by the direction of their lines and by name;
numbers and full or empty dots carry the meaning, never colour alone. The map is editor UI and is
never drawn on the projector. Words to use: *sees*, *no camera sees this*, *has taken over*, *1.6 s
behind*, *guessing*. Never: occlusion, track, calibration, confidence, lag.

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
  - `CHANGELOG.md` & `docs/reference/whats-new/0-17.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.

Note (2026-12-22, worktree-agent-aca4df23d684df82b): Written 2026-12-22, not built or run: see docs/plans/untested/who-sees-what.md
