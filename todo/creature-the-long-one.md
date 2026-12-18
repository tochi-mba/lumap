---
id: creature-the-long-one
title: New creature: The Long One, its head comes out while its tail is still going in
status: open
priority: 1
area: library
files: [crates/lumap-session/src/room.rs, crates/lumap-vision/src/room_fx/nature.rs, crates/lumap-vision/src/paint/light.rs, docs/design/creatures-and-illusions.md]
depends: [creatures-one-mind-roads-and-cover]
added: 2026-12-15
---

The first creature to build: it proves the roads, the cover and the single mind, and it is right
from every seat.

Pitch: One very long ribbon of a glowing animal threads itself through your room, in behind the
door, over the frame, across the front of the lamp, behind the wardrobe, so its head comes out
while its tail is still going in somewhere else.

The moment: You think three creatures are sliding along in three places. Then the head passes its
own tail and you see it is one. After a minute you notice the beat: each one starts at the head as
a bright band and runs down the body, so you can watch it go in behind the door and come out from
behind the lamp on time.

How it works: The body is the head's own past path: a point two metres back is where the head was
two metres ago. It is drawn as about sixty overlapping rounded plates, 40 to 70 projector pixels
wide and tapering, with a lantern rib every fourth plate, a blunt face, wide-set eyes and two long
whiskers: an original design, all maths. Trips alternate behind and in front of cover. In front,
the light lands on the real lamp or box, which is what makes it look near. Where the body crosses
itself the upper strand has a black rim, so you read over and under. It speeds up with the bar's
energy, curls toward a located controller, and stops at arm's length of a person's shadow, looks,
and goes round. After 23:00 it sleeps coiled round a door frame, breathing. With no scan it weaves
through the mapped surfaces' outlines. With no music a slow breath runs down it. With no people it
just travels.

Settings: Length, 1 to 4 frame widths (2). Speed, 0.02 to 0.3 frame widths a second (0.08). Beat
bands, 0 to 1 (0.5). Hides behind, a list of surfaces (all that stand off the wall).

Built from: roads and cover above; `crates/lumap-session/src/room.rs` (`Runtime`, `RoomSource`),
`crates/lumap-vision/src/room_fx/nature.rs` (`Drive`), `crates/lumap-vision/src/paint/light.rs`
for the glow, `room/signals.rs` for beats.

Hard part: the cut at a real object's edge. Three pixels out and it is a drawing of a worm. Use
surface outlines for cover, pull the light 2 to 3 pixels inside them, and let the body dim over
the last 20 pixels before it goes in.

Walking away: it lies on the surfaces and is really hidden by real things, so it is right from
everywhere.

Done when: a ten-minute simulated run keeps visible plus hidden length equal to the set length in
every frame and the head never moves further than speed times time; a render shows three loops of
one body; on the wall its cut at a lamp sits within 3 pixels of the lamp's edge.

Size: medium. Wow: 5.

## Docs & ADRs to update

- User documentation pages:
  - `docs/design/creatures-and-illusions.md` -- depth-aware creatures and 3D illusions.
  - `docs/design/screens.md` -- window/display capture, privacy cover, and phone trackpad.
  - `docs/design/library.md` -- Library browsing, starter clips, and presets.
  - `docs/design/room-effects.md` -- room effects responding to real room geometry.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-creature-the-long-one.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
