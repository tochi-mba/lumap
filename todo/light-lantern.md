---
id: light-lantern
title: Light: Lantern, tilt the controller and a pool of lamplight crosses the wall
status: open
priority: 2
area: library
files: [crates/lumap-vision/src/room_fx/topography.rs, crates/lumap-session/src/state/pad_motion.rs, crates/lumap-vision/src/spots.rs, crates/lumap-core/src/presence.rs, crates/lumap-app/src/editor/panels/steps/content.rs]
depends: []
added: 2026-12-15
---

Kind: scenery. Goes on: the whole projector (best with a scan).

Pitch: A pool of warm lamplight moves over the dark wall as you tilt the controller, and the real
shelf, door frame and vase throw long shadows that swing as it passes.

The moment: You carry the light past your own vase and its shadow stretches away across the wall.

How it works: One lamp with a place, a height off the wall and a flame's small unsteadiness (under
2 changes a second, under 10 %). Every spot is brighter the nearer it is and the more it faces the
lamp, from the scan's relief. Between the lamp and each spot it walks a line over the relief, and
anything taller than the line leaves that spot dark, softer the further the shadow falls. The
controller's tilt or stick moves it, or a phone torch the camera follows, or the mouse. Let go and
it stays where you put it: that is your reading light. After ten minutes with nobody moving it
sinks slowly to nothing, and any movement brings it back. No scan: a pool of lamplight with no
shadows. Nobody there: it drifts along the ledges as if someone were looking for something.

Settings: `Flame` (lantern / candle / steady lamp, default lantern); `Size of the pool` (10 to 60
% of the picture, default 28); `Falls asleep after` (off, 5 to 60 min, default 10); `Shadow
length` (0 to 100 %, default 60).

Built from: `RoomFields::relief`, `relief_grad`, `steps_proj` and `clutter_keep`; the moving lamp
already inside `crates/lumap-vision/src/room_fx/topography.rs`; pad motion in
`crates/lumap-session/src/state/pad_motion.rs`; torch following in
`crates/lumap-vision/src/spots.rs`; `crates/lumap-core/src/presence.rs` for the falling asleep.

Hard part: The scan's relief is rough, and rough relief makes dirty, crawling shadows. Cast
shadows only from the depth steps the scan is sure of and from objects mapped as surfaces, treated
as flat cut-outs with one height each. Work the shadows out at 320 by 180 and scale up.

Done when: with one box in the relief, the shadow is on the far side from the lamp at four lamp
places in a test, longer when the lamp is lower; a frame takes under 8 ms on the laptop.

Size: medium. Wow: 5.

Note (2026-12-15, angry-hermann): The shading exists: virtual_light_shade in crates/lumap-vision/src/depth.rs, tested and not used, and ScanData::room3d() gives the room in three dimensions from two cameras' scans, without a scale. So the lamp's place is a share of the picture's width, not metres, and where the depth is not known the tile says why (Room3d::says). Test that the lit side of a box follows the lamp.

## Docs & ADRs to update

- User documentation pages:
  - `docs/design/library.md` -- Library browsing, starter clips, and presets.
- UI copy, glossary & docs validation:
  - `docs/terms.json` & `docs/ordinary-names.txt` -- register any new user-facing labels, buttons, or glossary concepts.
  - Rebuild `site/` (`cargo xtask docs`) and run `cargo xtask check-docs` + `cargo xtask check-site-docs` before finishing.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-light-lantern.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
