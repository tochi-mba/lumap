---
id: a-colour-for-everyone
title: Several people at once, each with a colour, and nobody is recognised
status: open
priority: 2
area: vision
files: [crates/lumap-vision/src/hands.rs, crates/lumap-vision/src/gestures.rs, crates/lumap-vision/src/spots.rs, crates/lumap-vision/src/paint/mod.rs, crates/lumap-session/src/room.rs, crates/lumap-app/src/editor/live_camera.rs]
depends: [somebody-not-something]
added: 2026-12-15
---

The six colours are the first six of the one list of player colours (game-everybody-in), not a
second list.

What is wrong: **Only one hand and one torch count. Seen in the code.**
- `report.hands.first()` is the surest hand of this picture, so with two people the brush and the
  gestures jump between them. At most two hands are ever found (`hands.rs:95`). Two torches fight
  over one spot.
- Fix: this task, on top of the steady hand numbers of `lumap-vision/src/hands.rs`.

The plan: A colour for everyone.

**What:** Several people at once, each with a colour, without recognising anybody.
**Why the user would notice:** Two friends paint together and neither steals the other's brush.
**How:** Numbers from the hand tracker for hands, from `point-with-the-controller` for controllers, and from `somebody-not-something` for people. The first gets the
first colour, and so on through six colours that are easy to tell apart on a wall. A hand that
comes back within 3 s near the place it left keeps its colour; after that it is a new guest. A
hand belongs to the person whose box holds its wrist. One gesture reader per hand. For torches: up
to four spots, matched by nearest place, and told apart by colour if the torches have one
(`prefer_color` exists for this). Nothing is kept once they leave.
**Files:** `vision/gestures.rs`, `vision/spots.rs`, `vision/paint/mod.rs` (several pens),
`session/room.rs`, `live_camera.rs`.
**Needs:** 1; better with `somebody-not-something`.
**Risk and fallback:** Hands that cross may swap: the trail changes colour, nothing breaks.
**Done when:** A test with two drawn hands moving at once makes two unbroken lines in two colours;
they cross and part, and neither line jumps.
**Size:** medium. **Value:** 4. **Sure:** 4.

Paths: `core`, `session`, `app`, `sources`, `vision` stand for crates/lumap-core/src and so on.
Read from the code on 2026-12-15, not run: line numbers may have moved.

## Docs & ADRs to update

- User documentation pages:
  - `docs/rig/several-cameras.md` -- multi-camera calibration, walkaround, or audience-view behavior.
  - `docs/rig/camera.md` -- camera selection, orientation, and health readouts.
- UI copy, glossary & docs validation:
  - `docs/terms.json` & `docs/ordinary-names.txt` -- register any new user-facing labels, buttons, or glossary concepts.
  - Rebuild `site/` (`cargo xtask docs`) and run `cargo xtask check-docs` + `cargo xtask check-site-docs` before finishing.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-a-colour-for-everyone.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
