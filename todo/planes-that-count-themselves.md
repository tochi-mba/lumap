---
id: planes-that-count-themselves
title: Every wall, door and box face is found as its own flat face, with nobody clicking
status: open
priority: 1
area: scan
files: [crates/lumap-vision/src/facets/mod.rs, crates/lumap-vision/src/find/mod.rs, .claude/skills/lumap-show/references/fitting.md]
depends: []
added: 2026-12-15
---
Grow from seeds as CAPE does and let the score decide. Do not merge pairs of regions by smallest
plane error: that is the subject of US9412040, and the result should be the same either way.

The plan: Split into planes that count themselves.

What: Cells, merging, and one score with a price per plane, on relief instead of colour.
Why: Removes the faults listed at the end and the hand step "name the faces". Gain [real]: scan A
gave 23 planes of which 10 hold 90 % of the cells, scan B 13 (10 hold 99 %), the daylight scan 16
(10 hold 97 %), in about a second in JavaScript on a busy laptop. Borders followed the faces to
within a cell.
How:
1. Cells of 14 camera px (1/90 of the picture's width, so it scales with the camera). Robust plane
   in each (3 rounds, drop beyond 2.5 times the middle miss); a cell where under 70 % agree is
   *mixed* and waits.
2. Merge neighbouring regions, cheapest first. Cost is the added squared miss when both share one
   plane. Accept while that is statistically nothing (under 40 noise units) **or** small in pixels
   (added squared miss under 3 cells' worth of 0.7 px).
3. Join regions that do not touch but share a plane (two doors in one wall), same test. They stay
   separate faces that share one `m`.
4. The test that matters: merge touching regions if the shared plane moves the light by less than
   1.5 projector px (0.5 camera px) over 95 % of both. Without it a slightly bowed door split in
   two: 40 planes became 23, 29 became 13 [real].
5. Refine: score = capped miss per cell + price per border between different labels (lower along a
   photo edge) + price per plane. A few rounds of "each border cell takes the cheapest label,
   refit, drop planes that do not pay". A full graph cut only if the bench shows it earns it;
   write our own.
6. A region under 3 connected cells is not a face. Labels: plane number, curved, mixed, unread.
   Patent note: pairwise merging by smallest plane error is the named subject of US9412040
   (Mitsubishi Electric's lab). Either have the claims checked, or start from seeds and grow as
   CAPE does, then run step 5: the score is what decides, so the result should be the same
   [guess].
Files: new `crates/lumap-vision/src/planes/{mod,cells,split,labels}.rs`; `facets/mod.rs` stays for
colour; `find/mod.rs` takes planes first and colour patches inside a plane second.
Needs: `depth-for-every-reading` (or `scan-planes-fitted-properly`'s fit per cell in the
fallback). Photo edges help borders, not required. Gives: a label picture, plane numbers and
errors to every later stage.
Risk and fallback: splitting a bowed face, joining two nearly level ones. The pixel test in 4
decides both by what can be seen. When under 60 % of fine cells get a plane, keep today's finder
and say so.
Done when: on 12 synthetic rooms with a wall, side wall, door 3 cm in front, box and shelf, every
face over 1 % of the picture is one region with 90 % overlap, no ghosts; a white box on a white
wall is found. On the wall: each door, panel and box side lights in its own colour with nobody
clicking.
Size: medium. Value: 5. Sure: 4.

The faults:

- **No geometry in the face finder [code].** A white box on a white wall is one face; a poster on
  a wall is several. `Facet::flatness` is the share of pixels that have a reading, not how flat
  anything is, yet it raises the score of a "Flat face".
- **It works on `photo.png`**, which `fitting.md` forbids for tracing (edges sawtoothed 5 to 15
  px).
- **Tolerances wider than the room's own depth [code, real].** In the three scans, 27 of the 36
  largest planes had another plane closer than 11.5 projector px over their own area, and 25
  closer than 9 px. Today's wall and step tests cannot tell those apart. (Some of the 36 are
  narrow strips.) With the camera 0.5 m from the projector and the wall at 2.5 m, 11.5 px is about
  6 cm of depth.
- **A blend called the wall [real].** In scan B one plane at 11.5 px takes 77 % of the readings
  with a worst tenth over 8.6 px. Split properly, the largest three faces together hold 68 %, each
  with a middle miss of 0.3 to 0.6 px.

Stages 1 to 8, their order and who owns what are in docs/plans/one-scan.md. Marks: [code] read in
the source, [real] or [scan] measured on saved scans of one room with one phone and one projector,
[sim] a small simulation, [calc] worked out, [read] read in the paper, [docs] from the skill,
[found], [summary], [memory] and [guess] not checked. Check a [sim] or a [guess] before building
on it. Found on 2026-12-15.

## Docs & ADRs to update

- User documentation pages:
  - `docs/plans/one-scan.md` -- already named in task; update behavior and examples to match final code.
  - `docs/rig/scan.md` -- room scan workflow, aiming, and user recovery prompts.
  - `docs/reference/troubleshooting.md` -- add symptoms, diagnostic hints, and recovery steps for new failure/fallback states.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): None expected unless a non-obvious architectural, schema, or protocol trade-off arises during implementation (see docs/adr/README.md).
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.

Note (2026-12-22, lumap-todos): 2026-12-22 hand-over: work is on the local branch refs/heads/todo/planes-count at 7d16e350 in the repository at C:\Users\tochi\Documents\Code\lumap (not pushed, not in PR 65). Planes from readings; prototype 67 of 68 planes, 0 false. Needs lumap-session example planes built and run as planes --bench 12 --first 1. Nothing in the app uses it yet: connect to Ruler::carrier in outline_surface/shape.rs, the finder's carries(photo_outline), room_model fit(0) and crossings. planes-with-three-numbers closes with it.  How to do each step is in lead-handover-2026-12-22.md in the session notes folder.
