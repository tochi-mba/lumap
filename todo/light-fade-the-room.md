---
id: light-fade-the-room
title: Light: Fade the Room, your real room turns black and white and then goes away
status: open
priority: 1
area: library
files: [crates/lumap-session/src/scan/data.rs, crates/lumap-vision/src/room_fields/mod.rs, crates/lumap-session/src/state/editor_ops.rs, crates/lumap-vision/src/shadow.rs, crates/lumap-session/src/room/light_fx.rs, crates/lumap-vision/src/studio.rs, crates/lumap-app/src/editor/panels/steps/content.rs]
depends: [what-the-wall-gives-back]
added: 2026-12-15
---

Kind: scenery. Goes on: the whole projector (needs a scan).

Pitch: The colour drains out of your real room until it is a black-and-white film, then the doors
and shelves fade away too and only blank mist is left.

The moment: The red cushion is grey. Then you step into the light and you are the only thing in
colour.

How it works: In a dark room the projector is the only lamp, so it decides what every object sends
back. For black and white, each spot gets the colour of light that cancels its own colour (more
blue and green on red things) and keeps its brightness. For blank, each spot gets light in inverse
proportion to what it reflects, so pale door and darker wall come out the same grey. One slow
slider runs from true to grey to blank and back, over a minute. While the camera watches, the
place where a person stands gets plain white light instead, so people keep their colour. No people
or no camera: the room fades and returns by itself. No scan: the tile says it needs one and offers
it.

Settings: `How far` (colour / black and white / blank, default black and white); `Time to fade` (5
to 120 s, default 40); `Light level` (20 to 80 %, default 45); `People keep their colour` (on/off,
default on).

Built from: `ScanData::photo`, `white`, `black` and `map`
(`crates/lumap-session/src/scan/data.rs`); `RoomFields`
(`crates/lumap-vision/src/room_fields/mod.rs`); the linear-light sums in
`crates/lumap-session/src/state/editor_ops.rs`; people from `crates/lumap-vision/src/shadow.rs`;
runs as a room effect in `crates/lumap-session/src/room/light_fx.rs`.

Hard part: Being two pixels off draws bright and dark lines along every edge, and phone cameras
bend colours. Show the correction, photograph it, correct again, two or three rounds (about 10 s
with a slow phone), and soften it by the projector's own blur there. Very dark or very saturated
things cannot be fixed (light only adds), so clip them and aim for the level a quarter of the room
can reach, not all of it.

Done when: in the synthetic room (`crates/lumap-vision/src/studio.rs`, with coloured faces) the
spread of brightness over the readable wall falls to under a quarter of what it was, and average
colour strength to under a fifth. On the rig, a photo at "blank" where a visitor has to look for
the door.

Size: large. Wow: 5.

## Docs & ADRs to update

- User documentation pages:
  - `docs/rig/scan.md` -- room scan workflow, aiming, and user recovery prompts.
  - `docs/design/library.md` -- Library browsing, starter clips, and presets.
- UI copy, glossary & docs validation:
  - `docs/terms.json` & `docs/ordinary-names.txt` -- register any new user-facing labels, buttons, or glossary concepts.
  - Rebuild `site/` (`cargo xtask docs`) and run `cargo xtask check-docs` + `cargo xtask check-site-docs` before finishing.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-light-fade-the-room.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
