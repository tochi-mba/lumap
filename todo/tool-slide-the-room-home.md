---
id: tool-slide-the-room-home
title: Set-up tool: Slide the Room Home, after a knock, with no new scan
status: open
priority: 2
area: library
files: [crates/lumap-app/src/editor/scan/reveal.rs, crates/lumap-vision/src/placed.rs, crates/lumap-session/src/follow.rs, crates/lumap-vision/src/shift.rs, crates/lumap-app/src/editor/panels/steps/content.rs]
depends: []
added: 2026-12-15
---

Kind: tool. Goes on: the whole projector (needs a scan).

Pitch: Someone knocked the projector; lumap draws the room's own door frames and shelves in light,
and you nudge the projector until the drawing slides back on to the real ones.

The moment: The ghost of the room clicks on to the room, and every surface in the show is right
again with no new scan.

How it works: The edges the scan found are already stored in the projector's own pixels. Drawn as
they are, they lie exactly on the real edges if nothing has moved, and off to one side if it has.
Big arrows on the wall say what to do with your hands: turn left, tip down, twist. Lines that
match turn from amber to white. With a camera the arrows come from a fresh white and black photo,
repeated each time the projector stops moving; with none, you go by eye, which works. If it cannot
be got all the way back, the last few pixels go to the re-align lumap already has.

Settings: `Draw` (edges / edges and my surfaces, default both); `Line` (4 to 12 px, default 6);
`Arrows` (on/off, default on with a camera).

Built from: `ScanData::edges` and `found`; the glow in
`crates/lumap-app/src/editor/scan/reveal.rs`; `compare` and `Placed` in
`crates/lumap-vision/src/placed.rs`; the small-shift refit in
`crates/lumap-session/src/follow.rs`; the "projector moved" alert offers this first.

Hard part: The phone may have moved too, and then the arrows lie.
`crates/lumap-vision/src/shift.rs` already finds the camera's own shift; if it is unsure, drop the
arrows and keep only the drawing, which needs no camera.

Done when: a test moves a synthetic projector by 40 px and 1 degree and the arrows point the right
way for each; on the rig, a knocked projector is back within 4 px in under a minute.

Size: medium. Wow: 4.

## Docs & ADRs to update

- User documentation pages:
  - `docs/rig/scan.md` -- room scan workflow, aiming, and user recovery prompts.
  - `docs/rig/alignment.md` -- alignment check and post-bump realignment behavior.
  - `docs/design/library.md` -- Library browsing, starter clips, and presets.
- UI copy, glossary & docs validation:
  - `docs/terms.json` & `docs/ordinary-names.txt` -- register any new user-facing labels, buttons, or glossary concepts.
  - Rebuild `site/` (`cargo xtask docs`) and run `cargo xtask check-docs` + `cargo xtask check-site-docs` before finishing.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-tool-slide-the-room-home.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
