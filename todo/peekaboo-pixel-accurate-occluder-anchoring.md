---
id: peekaboo-pixel-accurate-occluder-anchoring
title: Anchor every Peekaboo creature to verified, snapped real occluder edges
status: open
priority: 1
area: looks
files: [crates/lumap-vision/src/room_fx/peekaboo.rs, crates/lumap-vision/src/room_fx/peekaboo/creature.rs, crates/lumap-vision/src/room_fx/peekaboo_tests.rs]
depends: [room-fields-clean-occluder-geometry]
added: 2026-12-29
---
Found in the 2026-12-29 real-scan visual audit (`5b5c-1` green creature peeking out of a tiny black wall speck, `3488-1` orange/green creatures inside a noisy TV hole/notch, and slight lip offsets on slanted edges).

**What is wrong today.**
- `Peekaboo` can anchor on tiny specks, noisy relief bumps, or discontinuous corners where there is no real continuous shelf/TV/curtain bezel behind the paws.
- Paws and crevice shading can sit a few pixels off slanted edges when a rail or rim sample is slightly displaced.

**Done looks like.**
- Every rail, peak, and unreached-rim candidate is snapped with `fields.snap_to_edge` and gated by `fields.occluder_span_ok` (while preserving synthetic `room(0)` shelf tests).
- `unreached_rim_places` enforces tangent rim continuity (`unreached_dt <= 2.5 px` at `+/- 0.7 * r`) and deeper backing (`(r * 0.9).max(5.0)`).
- `peak_places` requires `occluder_span_ok`.
- Creature paw and lip contact crevice shading sit cleanly on `lip_dist = 0` along slanted and straight rims.
- Regression tests prove a 10x4 wall speck spawns 0 creatures, an internal TV hole spawns 0 creatures, and a slanted edge snaps cleanly outward.

**Owner decision.** none.

## Docs & ADRs to update

- `docs/design/room-effects.md` (Peekaboo real-scan anchoring and edge snapping).
- ADR: none.
