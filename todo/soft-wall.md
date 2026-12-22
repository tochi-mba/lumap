---
id: soft-wall
title: Soft Wall: the whole scanned wall goes soft like cloth, and a hand presses out to meet yours
status: open
priority: 3
area: library
files: [crates/lumap-vision/src/room_fx/topography.rs, crates/lumap-session/src/vision.rs]
depends: [look-hand-in-the-door]
added: 2026-12-22
---
Split from look-hand-in-the-door on 2026-12-22: the door look is written (generator/library/hand_in_the_door.rs, not proved yet), and this is the whole wall. Its sheet of cloth over a baked hand (`settle`, `Cloth`) may be reused.

Pitch: Your wall turns to stretched cloth, and things press out of it from behind: a hand, a ball,
the beat.

The moment: You hold your hand up in the light and a hand presses out to meet it. Take yours away
and the dent sinks back slowly, like dough.

How it works: A height picture of the wall, never over 5 cm, shaded by the pinned lamp: bright on
slopes that face it, black on those that turn away, a short soft shadow beyond, and wrinkles that
run between two bumps near each other. Pushers are simple shapes: a ball, a palm with five
fingers, a shoulder, letters. Each lump brings its own pool, so the rest of the wall stays dark.
Real edges hold the cloth down like tacks, so it sags between the door frame and the shelf. Bass
pushes from the middle and treble drums with fingertips. A located controller makes a dent in the
wall around itself. With no people, hands wander and knock. With no scan the cloth is tacked at
the surface's edges. With no music it breathes.

Hard part: a camera on Wi-Fi lags, so an answering hand always comes late. Make late part of the
idea: it presses out a second after you hold still, and only where you have held still.

Walking away: 5 cm deep at most, so it holds to about 45 degrees.

What it needs: a tile named "Soft Wall" under Room FX or Creatures & 3D, not Looks, in the Design workspace's Library; "Scan the room first" when there is no scan; with a camera, the words "Hold your hand still in the light" once on the wall; the camera's lateness said in the tile's hover text ("It answers a moment after you hold still"); the Hands switch of todo/hands-off-switch-while-live.md turning the answering off.

Safety: light and people, so it is not written first: built, tested and read by a second person before it lands. No place brightens more than three times a second, a drum included; no large area at full white; every dent grows and sinks, never a cut.

Done when: a test shows the wall black away from every bump and no bump over 5 cm; a hand held still brings one hand out a second later and nothing where no hand was held; it runs with no scan, no people and no music; tried on the real rig.

## Docs & ADRs to update

- User documentation pages: docs/design/room-effects.md; docs/terms.json for the name; rebuild site/ (cargo xtask docs).
- Release notes: CHANGELOG.md and the What's new page of the version it ships in.
- A try-out card in tryout/ for the hand held still in the light.
- Implementer note: add any other page, picture or ADR found while building.
