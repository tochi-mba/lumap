---
id: creases-and-steps-meet-exactly
title: Where two faces meet, the edge is worked out and shared
status: open
priority: 1
area: scan
files: [.claude/skills/lumap-show/references/fitting.md, crates/lumap-vision/src/depth.rs, crates/lumap-session/src/outline_surface.rs, crates/lumap-vision/src/homography.rs, crates/lumap-vision/src/facets/mod.rs]
depends: [planes-that-count-themselves]
added: 2026-12-15
---

Two studies. Creases are built as the first says, from three-number planes. From the second only
steps 4 and 5 are new: steps are searched along the one direction in which the light can jump, and
the jump's sign says which side is in front.

The plan: Creases and steps: shared edges that meet exactly.

What: For every pair of touching faces decide: one plane, crease, or step; calculate creases.
Why: A door frame's corner, a box's front edge and a room corner are where two planes meet. Both
faces get the same line, so no gap and no overlap of light. Gain [real]: the crease calculated
twice from separate halves of the readings moved 0.31 camera px (middle of the 16 joins in scans A
and B where the crease runs within 10 px of the border), 0.06 to 0.4 for most, up to 5 for planes
almost level.
How:
1. Along the border compare both planes: difference in `k` times `g`, in px, with its error.
2. Near zero along the whole border: crease. Constant or larger than 3 errors: step; the nearer
   face (larger `k` towards the projector side, sign fixed once per scan) owns the edge.
3. Crease error: from both planes' `C`. Combine with the photo edge (about 0.3 px) by weight. If
   they disagree by over 3 errors keep the photo's line and mark the join unknown.
4. Where three creases meet is a corner: solve the three lines together; for a box corner use
   `m_1, m_2, m_3` directly, so it is exact.
5. A step: the edge stage finds the line; here it is carried over with the **nearer** plane, as
   `fitting.md` says, and the far face is cut where the near one hides it or shades it.
Files: new `crates/lumap-vision/src/planes/joins.rs`; `depth.rs` `Steps` gets filled from joins,
old way as fallback; `outline_surface.rs` `guard` uses the step side.
Needs: `depth-for-every-reading` (done), `planes-that-count-themselves`, edge lines. Gives: a list of
exact edges to the edge stage (search within `depth-for-every-reading` (done) px there), the neighbour
graph to object grouping and naming.
Risk and fallback: planes that are nearly level have no usable crease: its error says so, use the
photo.
Done when: on the bench a room corner is within 0.5 camera px in 95 % of rooms, and box corners
where three faces meet within 1. On the wall: two faces of a box in two colours with no dark or
double line.
Size: small after `planes-that-count-themselves`. Value: 5. Sure: 4.

The plan: Folds and steps from the projector's position.

What: Compute from two flat faces the line where they must meet, and the one direction in which
the map can jump. Use the first to find folds the eye hardly sees, the second to clean up steps.
Why: A white box's front and side can be equally bright, so the photo has no edge between them.
The map has. The error is 0.22 px at a right angle and 0.9 at 20 degrees with fine readings [sim].
For steps it removes the faults listed at the end and gives `every-edge-says-what-it-is` its
strongest evidence.
How:
1. For faces with maps H1 and H2 (camera to projector): `M = H1^-1 H2`, scaled so that its double
   eigenvalue is 1. Then `M - I = e a^T`, taken as the best rank 1 part. `a` is the fold as a line
   in the camera. `e` is the projector's position in the camera picture.
2. All faces share one `e`. Find it from all pairs, weighted, then fit each further face with only
   3 unknowns instead of 8: `Hi = H1 (I + e ai^T)`. Small faces should gain most: at 0.12 m with
   coarse readings, two separate fits miss the fold by 1.8 px [sim].
3. Accept a fold when the line crosses the gap between the two faces and the map is continuous
   there. Then look for the photo's edge within 3 errors of it. Turn over 45 degrees and no photo
   edge: use the line alone. Under 20 degrees: the photo places it and the line only names it.
4. Steps: across a step the projector coordinate can only move along one line, the projector's
   view of that camera ray. Search a run of readings along this direction for the place where it
   breaks, instead of comparing planes 18 px apart. Jumps in other directions are misreadings.
5. The sign of the jump says which side is in front.
Files: new `crates/lumap-vision/src/side/fold.rs`; `crates/lumap-vision/src/homography.rs`
(Hartley scaling); `depth.rs` and `facets/mod.rs` beside it.
Needs: faces from the planes stage, whose `creases-and-steps-meet-exactly` calculates the same
creases from 3-number planes. Build that one once, there. Steps `every-edge-says-what-it-is` and
`one-clean-photo-in-true-light` stay here. Gives it one shared `e`, and boxes whose edges meet.
Risk and fallback: nearly parallel faces give a wild line: its error says so, and it is not used
over 3 px. One flat wall only: there is no `e`, and `depth.rs` works as today.
Done when: a synthetic evenly white box has its front edge within 0.5 px at 90 degrees, and steps
within 2 px instead of 6 to 18. On the wall: a plain white box gets two faces that meet without a
gap or an overlap.
Size: medium. Value: 4. Sure: 4.

The faults:

- **Steps are only known to 6 to 18 px [code],** and nothing says which side is in front.

Stages 1 to 8, their order and who owns what are in docs/plans/one-scan.md. Marks: [code] read in
the source, [real] or [scan] measured on saved scans of one room with one phone and one projector,
[sim] a small simulation, [calc] worked out, [read] read in the paper, [docs] from the skill,
[found], [summary], [memory] and [guess] not checked. Check a [sim] or a [guess] before building
on it. Found on 2026-12-15.

Review 2026-12-22 (detail and UI/UX added; nothing above was changed):

Where it lives (checked by grep): `steps` is in `crates/lumap-vision/src/depth.rs` (about
line 92); `crates/lumap-vision/src/homography.rs`; `crates/lumap-vision/src/facets/mod.rs`;
`crates/lumap-session/src/outline_surface.rs`; the skill's rule about the nearer plane is
in `.claude/skills/lumap-show/references/fitting.md`. `planes/joins.rs` and `side/fold.rs`
do not exist yet. `depth-for-every-reading` is no longer on the list (it is ADR 0010:
done). `every-edge-says-what-it-is` and `one-clean-photo-in-true-light` are on the list.

This file holds two studies of one thing. The first lines say how they fit: creases come
from the first plan (three-number planes); from the second only its steps 4 and 5 are new
(searching for a step along the one direction the light can jump, and the sign of the
jump). Do not build the second plan's steps 1 to 3 as well.

Done looks like, added: the bench numbers of both plans' "Done when" are tests anybody can
run, with today's numbers printed beside them. One test runs a saved scan of a box through
the session's surface-making and checks that the two faces' shared edge is the same two
points in both surfaces (equal to the last bit). A step's nearer side is named in the
result and a test checks the sign on a room where it is known.

UI/UX:
- Nothing to press. After a scan, two faces of a box meet with no dark line and no double
  line, and a white box on a white wall gets its two faces.
- In the **Layers** list, faces that share an edge move together when that edge is
  dragged (see `a-correction-teaches-the-rest`); until that task is in, dragging one face
  opens a gap as today, and that is fine.
- A join lumap could not work out (planes almost level, or the photo disagrees) is marked
  "edge guessed" on the surface's row in words, with the step: "Drag it to the real edge."
- Scan time must not grow by more than 1 s on the bench room: measured, written down.
- Nothing changes in a show.
- Docs: `docs/rig/scan-details.md` (how edges are found), `docs/plans/one-scan.md`;
  CHANGELOG. An ADR is asked for below because the method is a choice: write it.

Split when taken: 1. creases from pairs of planes, shared by both faces; 2. corners where
three creases meet; 3. steps searched along the jump direction, with which side is in
front.

## Docs & ADRs to update

- User documentation pages:
  - `docs/plans/one-scan.md` -- already named in task; update behavior and examples to match final code.
  - `docs/rig/scan.md` -- room scan workflow, aiming, and user recovery prompts.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): docs/adr/NNNN-creases-and-steps-meet-exactly.md -- document algorithmic trade-offs, coordinate/channel assumptions, and fallback paths when hardware or sensors differ.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` (under 0.16.1) -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
