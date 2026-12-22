---
id: corners-from-crossings
title: Corners sit where sides really cross, and rounded ones are measured
status: open
priority: 1
area: scan
files: [crates/lumap-vision/src/features/shapes.rs, crates/lumap-session/src/outline_surface.rs, crates/lumap-vision/src/square.rs]
depends: [one-line-for-each-side]
added: 2026-12-15
---

The plan: Corners from crossings, with rounding measured.

What: A corner is where two fitted sides cross, with its own error. If the real tip is rounded,
measure the radius and keep it.
Why: Removes the faults listed at the end. Sides good to 0.2 px put a square corner within 0.28
px, but 0.57 when they meet at 30 degrees [calc]. A tip rounded by 10 px lies 4 px inside the
crossing [calc], so a corner detector would pull both sides in, and square light would spill past
a rounded phone, tray or cushion.
How:
1. Corner = `l1 x l2` (homogeneous). Its error follows from the errors of both lines and grows as
   1/sin of the angle. Under 15 degrees do not use the crossing.
2. Leave out of each side's fit the samples within one radius of the corner, then fit again. Two
   rounds settle it.
3. Work in the face's own plane, so a round corner is a circle and not an ellipse. Measure the gap
   g from the crossing to the real edge along the bisector. Radius `r = g / (1/sin(a/2) - 1)`,
   which is 2.41 g at 90 degrees. Then fit the arc, touching both sides, to the edge samples.
4. If r is under 1.5 px or under twice its error: call it sharp. If over: keep the four crossings
   for the warp, so the perspective stays right, and round the light with a mask.
5. Where three faces meet, the three folds must cross at one point. Solve the three together
   (`creases-and-steps-meet-exactly`).
6. Cut corners get a short fifth side when a straight piece fits better than an arc.
Files: new `crates/lumap-vision/src/side/corner.rs`; `crates/lumap-vision/src/features/shapes.rs`;
`crates/lumap-session/src/outline_surface.rs` (mask with arcs);
`crates/lumap-vision/src/square.rs`.
Needs: `one-line-for-each-side`. Gives the fitting stage corners with errors, and radii in cm once
sizes are known.
Risk and fallback: something sits on the corner: the arc fits badly, so keep the crossing and mark
it.
Done when: synthetic boxes with radii from 0 to 20 px give corners within 0.4 px and radii within
1 px, and no sharp corner is called round. On the wall: light on a rounded object follows the
round.
Size: small. Value: 4. Sure: 5.

The faults:

- **Corners are outline pixels, not crossings [code].** The code that fits a line to each side and
  crosses them (`fit_side`, `Line::intersect`) is marked `#[cfg(test)]`, so it is not in the
  product.

Stages 1 to 8, their order and who owns what are in docs/plans/one-scan.md. Marks: [code] read in
the source, [real] or [scan] measured on saved scans of one room with one phone and one projector,
[sim] a small simulation, [calc] worked out, [read] read in the paper, [docs] from the skill,
[found], [summary], [memory] and [guess] not checked. Check a [sim] or a [guess] before building
on it. Found on 2026-12-15.

Review 2026-12-22 (detail and UI/UX added; nothing above was changed):

Where it lives (checked by grep): `fit_side` is in
`crates/lumap-vision/src/features/shapes.rs` (about line 212) and, as the fault says, only
compiled for tests; `crates/lumap-vision/src/square.rs`;
`crates/lumap-session/src/outline_surface.rs`. There is no
`crates/lumap-vision/src/side/` yet. `creases-and-steps-meet-exactly` is named for step 5
and is not in `depends`: build steps 1 to 4 and 6 here, and leave the three-face corner to
that task.

Done looks like, added: the synthetic-box numbers are a test anybody can run. One test
runs a saved bench scan through the session's own surface-making path and checks that a
surface's corners equal the crossings of its fitted sides. A round-cornered box gets its
four crossings as the warp's corners and a rounded mask; rendering it with the software
renderer lights no pixel outside the round. A show saved with a rounded mask opens the
same in this version (an optional field; if the mask format must change, bump the schema
with a migration and a literal old file).

UI/UX:
- Nothing to press in the normal case: after a scan, light on a rounded tray or phone
  follows the round, and square things have crisp corners.
- Where a person can see and change it: the surface's **Masks & Pins** tab shows "Rounded
  corners: 12 px (measured)" with a slider named *Corner rounding*, and *Make them square*.
  Changing it is one undo. An expert can type the radius.
- A corner lumap is unsure of (something sits on it, or the sides meet at under 15
  degrees) is marked on the canvas with a small mark and the words "Corner guessed" in the
  surface's row, not by colour alone, with the next step: "Drag it to the real corner."
- Dragging a corner by hand still works exactly as today and wins over the measurement.
- Nothing changes in a show.
- Docs: `docs/rig/scan.md`, `docs/design/masks-and-pins.md`; CHANGELOG.

Size: small, one change once `one-line-for-each-side` is in. Rendering a rounded mask, if
it needs renderer work, changes oracle and shader together.

## Docs & ADRs to update

- User documentation pages:
  - `docs/plans/one-scan.md` -- already named in task; update behavior and examples to match final code.
  - `docs/rig/scan.md` -- room scan workflow, aiming, and user recovery prompts.
  - `docs/reference/troubleshooting.md` -- add symptoms, diagnostic hints, and recovery steps for new failure/fallback states.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-corners-from-crossings.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` (under 0.16.1) -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
