---
id: creature-the-lamplighter
title: New creature: The Lamplighter, one more lamp for every hour since sunset
status: open
priority: 3
area: library
files: [crates/lumap-core/src/sun.rs, crates/lumap-core/src/haptics/lamp.rs, crates/lumap-core/src/light_bridge.rs, crates/lumap-session/src/room.rs, docs/design/creatures-and-illusions.md]
depends: [creatures-one-mind-roads-and-cover]
added: 2026-12-15
---

Pitch: At real sunset a thin figure with a long pole walks your shelves and lights one small lamp,
and he comes back every hour to light the next.

The moment: His pole touches your game controller across the room and the controller really lights
up. Later you notice you can tell the time: the lamps lit are the hours since sunset.

How it works: He is 120 pixels of long coat, hat and pole, drawn in warm rim light, with a walk
tied to the distance covered. Lamps hang at real corners and the ends of ledges: a soft flame, a
small pool, and a hook of light. The order is fixed from near to far. At the set hour he goes
round backwards and puts them out. If lumap starts at 21:40 the right number are already burning
and he is wherever he should be. Flames lean on the beat. A person standing in his way makes him
lift his hat and wait. With no scan the lamps hang along the tops of the mapped surfaces; with no
controller there is no real lamp in the round.

Settings: Lamps, 3 to 12 (8). Puts them out at, an hour (23:30). Warmth, candle to white (candle).
Lights the controller, on or off (on).

Built from: `crates/lumap-core/src/sun.rs` (`sun_times`), `corners` and `ledges` in `RoomAnchors`,
`crates/lumap-core/src/haptics/lamp.rs` (`ControllerLocation` and the lamp's order of priority),
`crates/lumap-core/src/light_bridge.rs` as the pattern for wall and light bar moving together.

Hard part: the real light must come on as the pole touches, not half a second later. Send the
light bar's colour from the same plan that draws him and start it a frame early.

Walking away: right from everywhere.

Done when: a test at any minute of the evening gives the right count of lamps and one lamplighter;
the light bar's change and the touch fall within 100 ms in a recording; it is still pleasant on
the tenth evening.

Size: medium. Wow: 4.

## Docs & ADRs to update

- User documentation pages:
  - `docs/design/creatures-and-illusions.md` -- depth-aware creatures and 3D illusions.
  - `docs/rig/controllers.md` -- controller pairing, roles, and room location.
  - `docs/rig/sticks-and-rumble.md` -- stick calibration and haptic feedback.
  - `docs/design/library.md` -- Library browsing, starter clips, and presets.
  - `docs/design/room-effects.md` -- room effects responding to real room geometry.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-creature-the-lamplighter.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
