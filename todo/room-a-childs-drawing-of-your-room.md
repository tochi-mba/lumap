---
id: room-a-childs-drawing-of-your-room
title: New room effect: A child's drawing of your room, the whole room in crayon
status: open
priority: 2
area: library
files: [crates/lumap-sources/src/room_edges.rs, crates/lumap-vision/src/room_view.rs, crates/lumap-vision/src/facets/mod.rs, crates/lumap-app/src/editor/panels/steps/roomview.rs, crates/lumap-core/src/project/camera.rs, docs/design/room-effects.md]
depends: []
added: 2026-12-15
---

(Design on the room)

Pitch: The whole room turns into a crayon drawing of itself: wobbly outlines on every real edge,
scribbled colour that goes over the lines, and a sun with a face in the corner.

The moment: The colours are nearly right. The wardrobe is scribbled brown, the lamp yellow, and
there is a cat on the shelf that you do not own.

How it works: It works in the camera's picture of the room and goes over every surface and
projector as one drawing. Outlines come from the room's edges, drawn three slightly different ways
and swapped four times a second, so the line is alive. The biggest faces get one direction of
hatching in an exaggerated version of their real colour, one in five deliberately wrong. It draws
itself over a minute, adds its extras, then rubs a part out and tries again. Strokes lie on real
edges, so it is right from any seat. Only strokes are lit, about a quarter of the wall. No music
or people needed. No scan: not offered, like the rest of Design on the room.

Settings: Artist's age (3 to 10: wobble and overshoot, default 5); time to draw (20 s to 5 min,
default 60 s); extras (on); crayon, chalk or felt pen.

Built from: `crates/lumap-sources/src/room_edges.rs` as the model for content in camera space,
`blended_edges` in `crates/lumap-vision/src/room_view.rs`, `facets::segment` in
`crates/lumap-vision/src/facets/mod.rs`, the section in
`crates/lumap-app/src/editor/panels/steps/roomview.rs`.

Hard part: Real photos split into hundreds of faces. Take the scan's found outlines first, merge
neighbours of like colour, colour 12 at most and leave the rest as line. A child would. Redraw off
the render thread, four times a second.

Done when: On a test photo every long edge has a stroke within 4 px and at most 12 faces are
coloured (tests). On the wall people name what each thing is.

Size: medium. Wow: 5.

## Docs & ADRs to update

- User documentation pages:
  - `docs/design/room-effects.md` -- already named in task; update behavior and examples to match final code.
  - `docs/rig/camera.md` -- camera selection, orientation, and health readouts.
  - `docs/design/library.md` -- Library browsing, starter clips, and presets.
- UI copy, glossary & docs validation:
  - `docs/terms.json` & `docs/ordinary-names.txt` -- register any new user-facing labels, buttons, or glossary concepts.
  - Rebuild `site/` (`cargo xtask docs`) and run `cargo xtask check-docs` + `cargo xtask check-site-docs` before finishing.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-room-a-childs-drawing-of-your-room.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
