---
id: creature-eyes-in-the-gaps
title: New creature: Eyes in the Gaps, they open in the dark places of your room
status: open
priority: 2
area: library
files: [crates/lumap-core/src/presence.rs, crates/lumap-vision/src/shadowplay.rs, crates/lumap-session/src/room.rs, docs/design/creatures-and-illusions.md]
depends: []
added: 2026-12-15
---

Pitch: Pairs of eyes open in the dark places of your room, under the shelf, behind the lamp,
beside the wardrobe, and watch.

The moment: You step closer and the pair nearest you shuts. The others do not; they look at each
other. The second thing: each pair is somebody, always in the same hole, one sleepy, one nervous,
one who never blinks first.

How it works: The scan knows where the projector's light never reached and where the wall is
darkest. Each hiding place is given one resident for good, so nobody is ever in two places. Two
almond shapes each, 14 to 40 pixels, nothing else lit: the least light of anything here and the
best in a really dark room. They look straight out, which every viewer takes personally, and
glance at movement when the camera sees it. Other creatures passing by are followed by every pair.
They blink on the bar in music and close one by one through the small hours. With no scan they sit
under the lower edge of surfaces. With no camera they watch each other.

Settings: Residents, 2 to 9 (5). Shyness, 0 to 1 (0.5). Colour, warm, cold or each its own (each
its own).

Built from: `unreached_edges`, `darkness_pref` and `clutter_keep` in `RoomFields`,
`crates/lumap-core/src/presence.rs` (`last_pos`), the eyes that follow and blink in
`crates/lumap-vision/src/shadowplay.rs`.

Hard part: eyes drawn right where light cannot reach do not show. Place them 15 to 30 pixels
outside the rim of the dark patch, and test that both eyes land on the same surface.

Walking away: right from everywhere, and the stare improves with more people.

Done when: a test keeps each resident to its own hole for a whole night and no pair straddles a
depth step; a camera hiccup never makes them all shut at once.

Size: small, one or two days. Wow: 4.

## Docs & ADRs to update

- User documentation pages:
  - `docs/design/creatures-and-illusions.md` -- depth-aware creatures and 3D illusions.
  - `docs/design/library.md` -- Library browsing, starter clips, and presets.
  - `docs/design/room-effects.md` -- room effects responding to real room geometry.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-creature-eyes-in-the-gaps.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
