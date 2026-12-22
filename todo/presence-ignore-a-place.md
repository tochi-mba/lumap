---
id: presence-ignore-a-place
title: Draw a place on the camera picture that does not count as somebody
status: open
priority: 2
area: vision
files: [crates/lumap-vision/src/motion.rs, crates/lumap-session/src/vision.rs, crates/lumap-core/src/presence.rs, crates/lumap-app/src/editor/panels/steps/ambient/presence.rs]
depends: []
added: 2026-12-22
---

Split from `nobody-means-nobody` on 2026-12-22. It needs no person finder.

**What:** A person marks a television, a curtain or a window on the camera's picture as *Ignore
this*, and movement there no longer wakes the room or keeps it awake.
**Why:** Presence goes by movement over the whole picture. Measured on 2026-12-22 with
drawn 320x180 pictures through `MotionDetector` and `feed_presence`: a 48x27 television, a 28x16
cat walking and a curtain edge swaying 6 pixels each kept a room awake for ten minutes and woke a
dark one, on *Less sensitive* too; a still picture went dark.
**How:** rectangles per camera kept with the presence settings (optional field, serde default, no
schema bump), handed to the worker in `Wants` and left out in `MotionDetector::presence`. A camera
that is turned, flipped or trimmed carries them with it as zones are.
**UI/UX.** When the room will not rest, the card says where the movement is ("Movement by the
left edge") with *Ignore this* beside it. *Ignored here* places are drawn on that camera's picture
with *Stop ignoring*. A person can draw one, by keyboard too. Each is one undo step.
**Risk:** somebody who only ever sits inside an ignored place is not seen. Say so where it is drawn.
**Done when:** through the vision worker with a fake camera: a drawn television for an hour with
its place ignored rests and goes dark, somebody walking outside it still wakes the room, and a UI
test presses *Ignore this* and *Stop ignoring*. `docs/reference/troubleshooting.md` says what to do
when the room never rests.
**Size:** medium.

## Docs & ADRs to update

- User documentation pages:
  - `docs/plans/people-and-cameras.md` -- already named in task; update behavior and examples to match final code.
  - `docs/ambient/presence.md` -- presence detection and timed manual override rules.
  - `docs/ambient/room-switch.md` -- Room Mode / Ambient state lifecycle.
- UI copy, glossary & docs validation:
  - `docs/terms.json` & `docs/ordinary-names.txt` -- register any new user-facing labels, buttons, or glossary concepts.
  - Rebuild `site/` (`cargo xtask docs`) and run `cargo xtask check-docs` + `cargo xtask check-site-docs` before finishing.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-presence-ignore-a-place.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-17.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
