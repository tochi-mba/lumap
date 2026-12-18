---
id: straight-on-by-the-rooms-own-edges
title: Square means square on the wall, worked out from the room's own edges
status: open
priority: 1
area: scan
files: [crates/lumap-session/src/scan/surface/mod.rs]
depends: []
added: 2026-12-15
---

Needs no depth and works on one flat wall, so it can come early.

The plan: Straight on: each face's direction from its own edges.

What: Find "up" once for the room and "level" for each face from the photo's edges, and make a
surface square **on the wall** instead of square in the picture.
Why: The faults listed at the end, and the cheap case: it needs no depth, works on one flat wall,
and is what `depth-from-one-scan` eats.
Gain: up agrees within 0.2 degrees over eight edges [real]; with a 5 % focal error the shape is 2
% off at 40 degrees, 0.6 % at 20 [calc], against 23 % today.
How:
1. Lines from the full-size photo, straightened, over 40 px, with error `0.3 / sqrt(points)` at
   each end.
2. Up: the direction most near-upright lines share. Random pairs, then least squares on the angle
   between each line and the direction, capped. One for the room.
3. Level, per face: lines *on that face's readings* and not upright; the direction most of them
   share, and it must be square to up for the guessed focal within 3 degrees.
4. Face's direction `n = K^-1 v_level x K^-1 v_up`. True shape of a quad: send its corners through
   that plane and measure.
5. Feed every direction with its error to 1; take back the polished one.
6. Replace the first-pair rule in `level_surface_on_wall`; add `square_on_wall` beside
   `square_with_lens`. Keep "square as I see it" as a choice: stage seven notes it can look better
   from the sofa.
Files: new `crates/lumap-vision/src/calib/directions.rs`; `square.rs`;
`crates/lumap-session/src/scan/surface/mod.rs`.
Needs: `depth-for-every-reading`, stage five's lines, stage four's faces (or a rough outline).
Gives: true shape to stage seven, up to stage four.
Risk and fallback: shelves of slanted books, a picture hung crooked: needs 3 lines or 25 % of the
face's width in total, else no level for that face. Face nearly straight on: the level direction
runs to infinity, which is fine in rays, not in pixels, so always work in rays.
Done when: a synthetic 1 m square on walls turned 0 to 60 degrees comes out within 1 % with the
right focal, 3 % with one 5 % off. On the wall: a projected square on the most slanted face has
sides and diagonals equal within 2 % by tape.
Size: medium. Value: 5. Sure: 5.

The faults:

- **Square in the picture is not square on the wall [code].** On a wall seen at 40 degrees a true
  square comes out about a quarter too narrow: cos 40 = 0.77 [calc].

Stages 1 to 8, their order and who owns what are in docs/plans/one-scan.md. Marks: [code] read in
the source, [real] or [scan] measured on saved scans of one room with one phone and one projector,
[sim] a small simulation, [calc] worked out, [read] read in the paper, [docs] from the skill,
[found], [summary], [memory] and [guess] not checked. Check a [sim] or a [guess] before building
on it. Found on 2026-12-15.

## Docs & ADRs to update

- User documentation pages:
  - `docs/plans/one-scan.md` -- already named in task; update behavior and examples to match final code.
  - `docs/rig/scan.md` -- room scan workflow, aiming, and user recovery prompts.
  - `docs/rig/scan-details.md` -- scan internals, depth/lens estimation, and diagnostics.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): docs/adr/NNNN-straight-on-by-the-rooms-own-edges.md -- document algorithmic trade-offs, coordinate/channel assumptions, and fallback paths when hardware or sensors differ.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
