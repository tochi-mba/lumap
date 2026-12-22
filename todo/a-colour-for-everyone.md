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

Review 2026-12-22 (detail and UI/UX added; nothing above was changed):

Where it lives (checked by grep): the one-hand pick is `hands.first()` in
`crates/lumap-vision/src/pointer.rs`; `prefer_color` is in `crates/lumap-vision/src/spots.rs`;
the hand pen is `crates/lumap-session/src/room/hand_pen.rs`; the player colours are
`PLAYER_COLOURS` in `lumap_core::arcade`. `game-everybody-in` and `point-with-the-controller`
are no longer on the list (done or renamed): read the code, not those tasks. "Needs: 1" points
at a numbered plan that is not in this file; take it as the steady hand numbers of `hands.rs`.

Done looks like, added: the two-hands test goes in through the real path (frames into the
tracker, out as strokes of the hand pen), not through hand-built pens. A second test: a hand
that leaves and comes back within 3 s near the same place keeps its colour; after 3 s it gets
the next one. A test that nothing about a guest is written to the show file or the settings.

UI/UX:
- Nothing new to switch on: with hand paint running, a second person simply gets a colour.
  Say so in one line on the hand paint card: "Up to six people at once, each with a colour."
- Colour must not be the only tell in the editor: in the camera view each hand carries a
  number ("1", "2") beside its dot, and the card lists "1 blue, 2 orange". On the wall the
  colour is the point, so pick six that stay apart for colour-blind people (no red beside
  green at the same brightness) and test that in the list of colours.
- A seventh person: nothing breaks, they draw in the colour of whoever left longest ago; the
  card says "Six colours are in use".
- Crossed hands that swap colour: no message. The stroke goes on in the new colour.
- In a show: no editor marks on the projector, numbers only in the editor's camera view.
  Blackout hides every stroke as today.
- Privacy line on the card and in the guide: "lumap tells people apart only while they are in
  the picture. It does not know who anybody is and keeps nothing when they leave."
- Frame time: six gesture readers and four spots must stay inside the vision worker's slot;
  measure with the worker's own timing on a 30-frame clip with six drawn hands and write the
  number in the pull request.
- Docs: `docs/interactive/hands.md` (not `docs/rig/several-cameras.md`, which is about
  cameras), CHANGELOG.

Split when taken: 1. several hands with steady numbers through gestures and the pen;
2. several torch spots; 3. the card's words and the guide.

## Docs & ADRs to update

- User documentation pages:
  - `docs/rig/several-cameras.md` -- multi-camera calibration, walkaround, or audience-view behavior.
  - `docs/rig/camera.md` -- camera selection, orientation, and health readouts.
- UI copy, glossary & docs validation:
  - `docs/terms.json` & `docs/ordinary-names.txt` -- register any new user-facing labels, buttons, or glossary concepts.
  - Rebuild `site/` (`cargo xtask docs`) and run `cargo xtask check-docs` + `cargo xtask check-site-docs` before finishing.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-a-colour-for-everyone.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` (under 0.16.1) -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
