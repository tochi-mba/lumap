---
id: surfaces-in-true-perspective
title: Old surfaces can be remade true, and a rescan from a moved camera keeps round and ragged things true
status: open
priority: 1
area: scan
files: [crates/lumap-session/src/outline_surface.rs, crates/lumap-session/src/scan/rematch.rs, crates/lumap-app/src/editor/ui_tests/map_room_tests.rs]
depends: []
added: 2026-12-15
---

What is in (checked 2026-12-22 by its tests): one converter, `Ruler` in
crates/lumap-session/src/outline_surface/shape.rs, turns an outline into a level rectangle on its
own wall with the outline as its cut-out. *Use these*, Pick Surface, the lab's `outline_surface`
and now *Combine into one surface* (`Ruler::shape_round`: when nearly all the places are on one
wall, else the plain box, and it says so) all go through it. Tests: `outline_surface/shape_tests.rs`,
on drawn walls turned 40 degrees and a leaning door.

What is left, each its own change:

1. **A UI test for Combine.** The button (crates/lumap-app/src/editor/canvas_dock.rs) calls
   `add_all_as_one`, which has session tests only. Done looks like: a test in
   `ui_tests/map_room_tests.rs` presses *More*, *Combine into one surface* by name and reads the
   new surface's corners and the status line.
2. **A rescan with the camera moved.** Read from the code, not run: a rescan does not make boxes
   anew. It carries a surface by the map from its thing's old corners to its new ones
   (`FaceMove::carried`), and those are followed through the camera, so a true rectangle stays
   true while the two photos match. When they do not (`old_outline_now` in
   crates/lumap-session/src/scan/rematch.rs falls back to the new outline), a thing without four
   corners is known only by its upright box, and a box-to-box map loses the slant. Done looks
   like: first a test in `scan/again_tests.rs` that shows it on a round thing on a slanted wall,
   then the surface gets its shape from `Ruler` on the new outline.
3. **Remake it true.** Surfaces made before the converter keep their box. A line on the surface's
   inspector, "This surface was made before lumap learned true shapes", with one button *Remake it
   true*: one undo step, content, masks and pins kept. If a mask cannot be kept, say which and
   leave the surface alone. Never by itself, and greyed in a live show with the reason "Stop the
   show first". Accessible names; a UI test presses it.

Not here: sizes in centimetres are `sizes-in-centimetres`; the guessed focal length the
proportions lean on is `the-phones-focal-length`; the ruler on a real side wall is the try-out
card `true-shapes-on-a-side-wall`.

## Docs & ADRs to update

- `docs/design/picking-surfaces.md` (its last lines on "Surfaces you already have" change with 3),
  `docs/design/surfaces.md` and `docs/rig/scan.md`.
- `CHANGELOG.md` and the current page of `docs/reference/whats-new/`.
- Implementer note: keep this list current.
