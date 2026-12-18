---
id: room-fill-it-with-light
title: New room effect: Fill it with light, hold a torch on something and colour floods it to its real edges
status: open
priority: 2
area: library
files: [crates/lumap-session/src/room.rs, crates/lumap-vision/src/room_fx/kintsugi.rs, crates/lumap-vision/src/wand.rs, crates/lumap-session/src/vision.rs, crates/lumap-core/src/project/camera.rs, docs/design/room-effects.md]
depends: []
added: 2026-12-15
---

(painting)

Pitch: Point your phone's torch at something real and hold still: colour wells up from that spot,
floods the thing to its real edges, and stops.

The moment: It stops exactly at the edge of the door, and nobody mapped the door.

How it works: When the torch has rested in one place for a second, that place is the tap. The
colour spreads outward by the shortest way that does not cross an edge or a depth step, with a
bright lip on its front, for two seconds. If the spot is inside an object the scan found, that
outline is the wall of the bath. Point again for the next colour; draw a circle to empty it. The
delay: you are holding still, so 1.5 s late reads as the light soaking in. People take turns with
the torch and the room stays coloured all evening. No music needed. No camera: the Simulated
Wall's pointer works for trying it. No scan: not possible.

Settings: Hold time (0.5 to 3 s, default 1); colours (a palette that moves on, or one); how long
it stays (1 minute to for ever, default for ever); surface (flat, rippling, bright at the edges).

Built from: `PaintInput::Light` and `pen_position` in `crates/lumap-session/src/room.rs`, the
shortest-way search in `crates/lumap-vision/src/room_fx/kintsugi.rs`, `pick` in
`crates/lumap-vision/src/wand.rs`, and `PaintFloor` in `crates/lumap-session/src/vision.rs`, which
already stops paint being taken for the torch.

Hard part: One gap in an edge and the wall floods. Treat anything within 3 px of an edge as
closed, cap a fill at a quarter of the frame, and if it hits the cap draw a soft 60 px puddle
instead.

Done when: In a test frame a closed box fills to 98 % with nothing outside, and a box with a 4 px
gap still holds.

Size: medium. Wow: 5.

## Docs & ADRs to update

- User documentation pages:
  - `docs/design/room-effects.md` -- room effects responding to real room geometry.
  - `docs/rig/camera.md` -- camera selection, orientation, and health readouts.
  - `docs/design/library.md` -- Library browsing, starter clips, and presets.
  - `docs/design/creatures-and-illusions.md` -- depth-aware creatures and 3D illusions.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): docs/adr/NNNN-room-fill-it-with-light.md -- document algorithmic trade-offs, coordinate/channel assumptions, and fallback paths when hardware or sensors differ.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
