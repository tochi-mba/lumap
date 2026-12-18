---
id: room-let-it-fly
title: New room effect: Let it fly, a hand shadow comes off the wall as a bird
status: open
priority: 2
area: library
files: [crates/lumap-vision/src/shadow.rs, crates/lumap-vision/src/shadowplay.rs, crates/lumap-vision/src/room_fx/fireflies.rs, crates/lumap-session/src/room/shadows.rs, crates/lumap-core/src/project/camera.rs, docs/design/room-effects.md]
depends: [catch-a-still-shadow]
added: 2026-12-15
---

Pitch: Hold up any hand shadow and keep still for a second: it comes off the wall as a bird, flaps
twice and flies to your shelf.

The moment: Any shape works. A fist, a rabbit, two hands, a child's whole arm. After an hour there
is a flock on the shelf made of everyone's hands.

How it works: A steady pool of lamplight invites hands. The still-shadow catcher takes a
hand-sized shadow (0.3 to 6 % of the frame), finds its long axis, and folds the two halves about
it, narrowing and widening them: any outline folded like that reads as wings. Birds are drawn as
warm light, always brighter than the pool, so the camera never takes one for a new shadow. They
steer like the fireflies, perch on ledges and corners, shuffle up for each other, and take off
together on a loud bar. The delay: holding still is the spell, so a bird that leaves two and a
half seconds later reads as the spell working. Every hand in the light is caught separately. No
camera: a few birds cut from the room's own found outlines live there. No scan: the camera cannot
place hands, so it asks for one.

Settings: Flock (5 to 40, default 20); pool size (0.2 to 0.6 of the width, default 0.4); how long
they stay (10 minutes to all night, default all night); colour.

Built from: `crates/lumap-vision/src/shadow.rs` (mask), the settling and following in
`crates/lumap-vision/src/shadowplay.rs`, the perches in
`crates/lumap-vision/src/room_fx/fireflies.rs`, the expected picture in
`crates/lumap-session/src/room/shadows.rs`.

Hard part: Catching a head or an elbow. Ignore anything wider than a third of the pool; cut an arm
at its narrowest place.

Done when: A shape fed still for a second gives one bird, the same shape moving gives none, two
shapes give two (tests). On the wall a child gets a bird on the first or second try.

Size: medium. Wow: 5.

## Docs & ADRs to update

- User documentation pages:
  - `docs/design/room-effects.md` -- already named in task; update behavior and examples to match final code.
  - `docs/rig/camera.md` -- camera selection, orientation, and health readouts.
  - `docs/design/library.md` -- Library browsing, starter clips, and presets.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-room-let-it-fly.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
