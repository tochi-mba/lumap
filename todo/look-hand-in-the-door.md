---
id: look-hand-in-the-door
title: New look: Hand in the door, the door goes soft and something presses out
status: open
priority: 2
area: library
files: [crates/lumap-session/src/vision.rs, crates/lumap-vision/src/room_fx/topography.rs, crates/lumap-core/src/looks.rs, crates/lumap-core/src/project/generators.rs]
depends: [looks-know-hour-beat-and-dial]
added: 2026-12-15
---

One cloth, two sizes: a door first, then the whole wall, where it can answer a hand held still.

Pitch: The door goes soft like stretched cloth, and a hand presses out from the other side.

The moment: The fingertips show first, five small dents, then the whole palm, then it draws back
and the door is a door.

How it works: The door is lit evenly. A baked height map of a hand, one of three poses, rises
through the surface: what shows is the hand's height less the gap still left, so fingertips appear
before the palm as they would through cloth. Soft shading, a few centimetres of depth. Every half
minute it tries another place. *Who is there* can be set to cat's paws, which knead. With music a
press lands on the beat. With none it keeps its slow round.

Settings: who is there (hand, two hands, cat's paws; default hand, the dial); speed (0.5 to 1.5,
default 1); door tint (default neutral warm); Move with the music (off).

Built from: the relief part, a baked hand made of rounded capsules, `come_and_go` in `scenes.rs`.

Hard part: a bad hand looks like a glove. Build the height map from real proportions with soft
joins, at 160 pixels across, and look at it on the wall before anything else.

Done when: a test shows the door is perfectly even before and after a press; a strip of five
renders shows fingertips, then palm, then away.

Cost: medium while pressing, about a third of the surface shaded from the baked map. Light between
presses.

Size: medium. Wow: 5.

Also asked for as "Soft Wall" (creatures 3d), to fold in:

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

## Docs & ADRs to update

- User documentation pages:
  - `docs/design/library.md` -- Library browsing, starter clips, and presets.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-look-hand-in-the-door.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
