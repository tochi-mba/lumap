---
id: surfaces-in-true-perspective
title: Every surface is a true rectangle on the wall, whatever its shape
status: open
priority: 1
area: scan
files: [crates/lumap-session/src/outline_surface.rs, .claude/skills/lumap-show/scripts/showtools.py, crates/lumap-vision/src/features/shapes.rs, crates/lumap-vision/src/find/mod.rs]
depends: []
added: 2026-12-15
---
Two studies of one fault: a polygon or a circle is put in an upright box and loses its
perspective. Build one converter (outline on its plane, to a true rectangle, to four corners plus
a cut-out).

The plan: True shape: the surface is a rectangle on the wall, not on the projector.

What: Every surface's warp is the smallest real rectangle around it, measured on its own plane.
Why: The faults listed at the end. Four corners of a *real* rectangle pinned to the projector give
exact perspective, so circles are round and text is upright on any slant, with no mesh, whatever
the camera's lens does (the lens only bends the photo, not the light).
How:
1. Outline corners, straightened, go onto the plane: `P = (point on plane in cm)` with 3D.
2. Its axes: the longest pair of parallel sides, else the crease with the floor or wall, else up.
3. Smallest rectangle along those axes; its corners through `S + e m^T` to projector px are the
   quad.
4. Four sides already within 0.5 camera px of that rectangle: use the outline's own corners and no
   mask. Otherwise a window mask in surface space. A disc or an ellipse on a plane becomes a
   square and an inscribed circle mask, as in `circle_mask`.
5. Corners outside the picture are kept (the warp needs them); the lit part is clipped, not the
   quad.
6. Store width and height in cm for content. Without 3D: use a pair of long parallel edges in the
   photo, or the camera's level, as `square.rs` does.
Files: `crates/lumap-session/src/outline_surface.rs` (`add_bounded`, `add_suggestion`), new
`crates/lumap-vision/src/planes/frame.rs`.
Needs: planes and outlines; stage three for true cm.
Risk and fallback: a wrong focal length makes the rectangle a little long or short; the corners
still sit on the object because they come from its outline.
Done when: on the bench an L-shaped face on a wall at 40 degrees shows a checker with square
fields within 1 %. On the wall: a circle drawn on a side wall measures round with a ruler.
Size: small. Value: 4. Sure: 5.

The faults:

- **Polygons and round things lean [code].** `add_bounded` uses the upright box in *projector*
  pixels as the warp, so art on them is slanted by the projector's angle.

The plan: The right kind of surface, always in perspective.

What: Decide for each face whether it is a quad, a polygon, a circle or a curve. Whatever its
outline, give it a frame that lies on the object.
Why: The faults listed at the end. A clock on a round table looks like a clock on that table, and
a panel with a broken corner still has straight pictures.
How:
1. **Outline**: try in order four lines; five to twelve lines; an ellipse (a circle seen at a
   slant); a free outline of up to 64 points. Score `misfit / s^2 + k ln(n)`, with `k` the number
   of unknowns (8, 2 per side, 5, 2 per point). Lowest wins, and a simpler one within 6 of the
   best wins. A free outline is always marked "check".
2. **Frame**, for anything flat: the smallest rectangle *on the plane* that holds the outline,
   with two sides running to each of the plane's vanishing points (`rectified` in `showtools.py`
   does this by hand). Surface = `WarpKind::Quad(frame)`; outline = `Mask::window` in the frame's
   space. An exact quad needs no mask.
3. **Circle**: on its plane the rim must be round. Turn the ellipse back with `H` and the true
   shape of the plane. If its two widths agree within 4 %, make it exactly round, with the frame
   its square. Otherwise it stays an ellipse.
4. **Directions**: squared to the object's own best edges (a door's raised panel beat the door's
   own long sides by 1.5 degrees [doc]). Fewer than two good edges one way: keep the fitted quad.
5. **Curved**: only when the flat test fails (`flat-or-curved-the-readings-decide`) *and* there
   are at least 6 readings in each cell of the mesh. A lamp or a column is straight one way, so
   force that: bend only across. Fit the Bezier points by least squares with a smoothness term.
   `WarpKind::Bezier`.
6. Too few readings for a curve: keep the flat frame and the outline as mask. This is what worked
   on the rig [doc].
Files: new `crates/lumap-vision/src/room_model/kind.rs`; ship `refine_polygon` and `refine_circle`
from `features/shapes.rs`; `find/mod.rs` (as the fallback);
`crates/lumap-session/src/outline_surface.rs` (`add_bounded` takes a frame).
Needs: `one-solve-for-the-whole-room` and `cut-outs-sharp-as-the-projector` (done); the flat test; the
plane's true shape for step `cut-outs-sharp-as-the-projector` (done). Gives `sizes-in-centimetres` and
`margins-that-know-why` their frame.
Risk and fallback: a wrong frame skews the picture though the light's edge is right. The test: the
frame's right angles must fit the plane's 3D within 2 degrees; otherwise use today's box.
Done when: on the bench the kind is right for 95 % of faces over 1 % of the picture; a disc at 50
degrees gives a drawn circle that is round within 2 %. On the wall: a ring drawn on the lamp's
disc touches its rim all the way round.
Size: medium. Value: 4. Sure: 4.

The faults:

- **Suggestions are ragged.** [scan] 46 of the 48 top suggestions are outlines of 63 to 418
  points. Nobody would accept one.
- **Anything but a quad loses its perspective.** [code] `add_bounded` puts polygons and circles in
  an upright box in projector pixels. The picture on a slanted round table is neither square to
  the table nor in perspective.

Stages 1 to 8, their order and who owns what are in docs/plans/one-scan.md. Marks: [code] read in
the source, [real] or [scan] measured on saved scans of one room with one phone and one projector,
[sim] a small simulation, [calc] worked out, [read] read in the paper, [docs] from the skill,
[found], [summary], [memory] and [guess] not checked. Check a [sim] or a [guess] before building
on it. Found on 2026-12-15.

What is left, in plain words (from the two notes at the end, 2026-12-22): the converter is in
and new surfaces from a scan are true rectangles on their own wall. Still wrong:
1. *Combine into one surface* still makes an upright box in projector pixels.
2. A rescan still makes upright boxes.
3. Surfaces made before this change keep their old box until remade.
4. Width and height in centimetres are not stored or shown (this is also the to-do
   `sizes-in-centimetres`, still open: do it there, not twice).
5. Proportions lean on a guessed focal length (see `the-phones-focal-length`).
6. Nothing was measured in a real room (ruler on a circle on a side wall).

Where it lives (checked 2026-12-22): the converter is in
crates/lumap-session/src/outline_surface/ (shape.rs, `Ruler::carrier`); the *Combine into one
surface* button is in crates/lumap-app/src/editor/canvas_dock.rs; `add_surface_shaped` is in
crates/lumap-session/src/state/objects.rs; rescans are in crates/lumap-session/src/scan/rematch*.rs
and again_tests.rs. `cut-outs-sharp-as-the-projector` is no longer on the list.

Done looks like: a session test combines two found faces on a wall at 40 degrees and the result's
checker has square fields within 1 %; a rescan test (scan/again_tests.rs) keeps a true rectangle
true; a UI test presses *Combine into one surface* by name and reads the new surface's size. The
ruler check is a card in tryout/ for the owner, not a claim.

UI/UX: the person presses nothing new. Where a shape rests on a guess, the surface already says
so; keep those words and add the size beside the surface's name in the list and inspector as
"about 82 by 204 cm" (the word "about" whenever the focal length is a guess, never a bare
number). For surfaces made before this change, do not move anything by itself: a line on the
surface's inspector, "This surface was made before lumap learned true shapes", with one button
*Remake it true*, one undo step, and the content, masks and pins kept. If remaking cannot keep a
mask, say which and leave the surface alone. Never during a live show: the button is greyed with
the reason "Stop the show first". Every new control has an accessible name. Guide:
docs/design/surfaces.md and docs/rig/scan.md; CHANGELOG line.

Split when taken:
1. Combine and rescans use the converter (one change).
2. *Remake it true* for old surfaces.
3. The rig card and what it found.
Sizes in cm go to `sizes-in-centimetres`.

## Docs & ADRs to update

- User documentation pages:
  - `docs/plans/one-scan.md` -- already named in task; update behavior and examples to match final code.
  - `docs/rig/scan.md` -- room scan workflow, aiming, and user recovery prompts.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-surfaces-in-true-perspective.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-17.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.

Note (2026-12-22, lumap-todos): 2026-12-22: the converter is in (outline_surface/shape.rs, Ruler::carrier picks the plane): L-shapes, circles and leaning doors get a level rectangle on their own wall, a guess is said. Left: compare with the tuned scans, Combine into one surface and rescans still use upright boxes, width and height in cm, measure a circle on a side wall with a ruler.

Note (2026-12-22, lumap-todos): 2026-12-22: the main part is merged in PR 65 (true shapes). Left: Combine into one surface and rescans still make upright boxes, existing surfaces need remaking, proportions depend on a guessed focal length, nothing measured in a real room.
