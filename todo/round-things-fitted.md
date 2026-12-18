---
id: round-things-fitted
title: Balls, cylinders, lampshades and bowls get an exact curve from their outline
status: open
priority: 2
area: scan
files: [crates/lumap-vision/src/features/shapes.rs, .claude/skills/lumap-show/scripts/showtools.py, crates/lumap-vision/src/find/mod.rs]
depends: [planes-that-count-themselves, one-line-for-each-side]
added: 2026-12-15
---

The plan: Round things: outline plus four numbers.

What: Ball, cylinder, lampshade and bowl from their outline in the photo and a handful of
readings.
Why: The faults listed at the end, and round things have the fewest readings. For all of these
shapes `k = a.X + t sqrt(X^T E X)`, and `X^T E X = 0` is the outline: an ellipse for a ball, the
two side lines for a cylinder or a cone. The photo gives `E`; then `a` (3) and `t` (1) are a plain
4x4 least squares. Error in projector px, middle / worst twentieth, 8 px bands, outline noise 0.4
px [sim]:

| Shape, readings | flat plane | curved fit like `fit_poly_map` | outline + 4 numbers |
| --- | --- | --- | --- |
| ball, 15 | 5.1 / 14.0 | 2.2 / 7.4 | 0.8 / 3.0 |
| ball, 50 | 4.9 / 12.4 | 1.3 / 3.4 | 0.45 / 1.5 |
| cylinder, 50 | 3.6 / 10.6 | 1.0 / 2.9 | 0.36 / 1.2 |
| lampshade, 50 | 4.4 / 13.7 | 1.3 / 4.5 | 0.38 / 1.4 |

How:
1. Candidates: regions called curved; 3 or more neighbouring strips with creases running the same
   way; outlines with an ellipse arc, or two long straight sides joined by arcs.
2. Outline from the edge stage: ellipse (ball), or two lines (cylinder, cone). `E` is the conic,
   or `-(l1 l2^T + l2 l1^T)`, with `X^T E X` positive inside.
3. Solve `(a, t)` with band weights, 3 robust rounds. `t` has the sign that bulges towards the
   viewer; for the inside of a bowl the other sign.
4. Compare with a plane and with the mesh: keep only if the squared miss falls clearly (F-test 1
   %) **and** it moves the light by over 0.5 camera px. Ball against cylinder: the outline
   decides.
5. With 3D: turn it into a true ball or cylinder in cm and refine those 4 to 6 numbers; a lamp's
   axis joins `one-solve-for-the-whole-room` as "upright".
6. The surface: a small mesh. A cylinder gets angle across and height down, a ball or a bowl a
   square around it with a circle mask. Keep 8 degrees off the sides, where light grazes. Bowl:
   rim (flat ellipse, own plane), inside and outside are separate surfaces.
7. Top and bottom edges of a cylinder are flat ellipses: fit them to the edges as planes square to
   the axis.
Files: new `crates/lumap-vision/src/round.rs`; `features/shapes.rs` gains an ellipse fit (from
`showtools.py` `fit_ellipse`, `snap_rim`); `find/mod.rs` kind `Ellipse`; `lumap-core` warp for 10.
Needs: `depth-for-every-reading`, outlines, `flat-or-curved-the-readings-decide`'s mesh writer.
Risk and fallback: shiny or see-through shades read nothing; then it is a flat disc or quad at the
rim's plane, marked unsure. A vase is none of these: use 10.
Done when: on the bench a 20 cm cylinder and a 24 cm ball with 50 readings map within 1 camera px
over the middle 80 %. On the wall: stripes on a lampshade stay straight and even, seen from the
sofa.
Size: medium. Value: 4. Sure: 4 for the maths, 3 for real lamps.

The faults:

- **Nothing curved, ever [code].** No code makes a Bezier mesh from a scan. `find` knows circles
  in projector pixels only, and a round thing seen at a slant is an ellipse.

Stages 1 to 8, their order and who owns what are in docs/plans/one-scan.md. Marks: [code] read in
the source, [real] or [scan] measured on saved scans of one room with one phone and one projector,
[sim] a small simulation, [calc] worked out, [read] read in the paper, [docs] from the skill,
[found], [summary], [memory] and [guess] not checked. Check a [sim] or a [guess] before building
on it. Found on 2026-12-15.

## Docs & ADRs to update

- User documentation pages:
  - `docs/plans/one-scan.md` -- already named in task; update behavior and examples to match final code.
  - `docs/rig/scan.md` -- room scan workflow, aiming, and user recovery prompts.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): None expected unless a non-obvious architectural, schema, or protocol trade-off arises during implementation (see docs/adr/README.md).
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
