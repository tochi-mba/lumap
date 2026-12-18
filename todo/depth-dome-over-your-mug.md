---
id: depth-dome-over-your-mug
title: New 3D piece: Dome over Your Mug, shake the controller and it snows inside
status: open
priority: 2
area: library
files: [crates/lumap-vision/src/physics/snow.rs, crates/lumap-core/src/rules/shake.rs, crates/lumap-session/src/state/pad_motion.rs, crates/lumap-session/src/room.rs, docs/design/creatures-and-illusions.md]
depends: []
added: 2026-12-15
---

Pitch: A glass dome closes over a real thing on your table or shelf, and when you shake the game
controller, it snows inside.

The moment: You shake the controller, the snow flies up round your own mug, swirls, and settles on
its real rim.

How it works: Pick the object. A dome is drawn round it on the wall behind: a thin bright edge,
two long soft reflections that drift, a wooden foot where it meets the ledge. Snow falls only
inside. Flakes behind the object are hidden by it; flakes in front light up as they cross it; the
rest settle along its real top edge and on the ledge inside the ring. Shaking, read from the
accelerometer, throws it all back up. On its own it stirs on the bar, or every few minutes. The
hour sets what falls: gold dust at sunset, snow at night, petals in the morning. With no
controller a button, a rule or a hand passing through it shakes it. With no scan the object's
mapped outline is enough.

Settings: Object, a surface. Dome size, 1.2 to 2.5 times the object (1.6). What falls, by the
hour, snow, gold, petals or ash (by the hour). Shake with the controller, on or off (on).

Built from: `crates/lumap-vision/src/physics/snow.rs`, `crates/lumap-core/src/rules/shake.rs` and
`crates/lumap-session/src/state/pad_motion.rs`, the surface's outline, pins.

Hard part: a shiny table throws the light all over the wall. Draw the foot only on the wall side
of the ledge unless the surface is known to be matte, and keep the glass edge thin.

Walking away: the snow on the object is on the object, so it is right from everywhere. The dome
stands about 12 cm out and holds to about 24 degrees; after that it reads as a glow behind the
mug.

Done when: a test keeps every flake inside the dome and finds a drift along the object's top edge;
a shake shows on the wall within a tenth of a second.

Size: medium. Wow: 5.

## Docs & ADRs to update

- User documentation pages:
  - `docs/design/creatures-and-illusions.md` -- depth-aware creatures and 3D illusions.
  - `docs/design/library.md` -- Library browsing, starter clips, and presets.
  - `docs/design/room-effects.md` -- room effects responding to real room geometry.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): docs/adr/NNNN-depth-dome-over-your-mug.md -- document algorithmic trade-offs, coordinate/channel assumptions, and fallback paths when hardware or sensors differ.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
