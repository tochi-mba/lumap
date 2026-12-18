---
id: depth-for-every-reading
title: One rule for the whole room turns every reading into a depth, and finds the lens's bend
status: open
priority: 1
area: scan
files: [crates/lumap-vision/src/homography.rs, crates/lumap-session/src/scan/data.rs, crates/lumap-vision/src/lens.rs]
depends: []
added: 2026-12-15
---

One rule and one lens bend in the whole app. Built here, once; every other stage reads it. Today's
flat-wall lens fit answered 'no bend' on real scans where the bend is 25 to 30 px in the picture's
corner.

The plan: Relief: one number per reading.

What: Fit the one two-view rule of the room to all readings, with the lens bend, and turn each
reading into a single relief number with its error.
Why: Removes the faults listed at the end. All later steps become straight-line fits. The user
sees faces found by shape, so a white box on a white wall counts. Gain [real], middle distance of
readings from the rule: 0.53, 0.42, 1.43 projector px in three scans of one room on different days
(the last a weak daylight scan). The lens bend came out the same each time (k1 = 0.03, search step
0.015) with no flat wall needed.
How:
1. Clean and weight as in step 0. Use the finest bands only (the finest 40 % or up to 16 px wide).
2. 400 draws of 14 readings from different cells; solve the 9 unknowns of `F` (scaled pixels) by
   the smallest eigenvector; score on 1200 readings with a capped loss (cap 2.5 sigma).
3. Refine on 5000 readings, 8 rounds, distances measured to the line, cap shrinking from 4 to 2
   sigma. **Random draws are needed**: started from plain least squares, the daylight scan stopped
   at 4.0 px instead of 1.4.
4. Lens: try `k1` in steps of 0.06, 0.03, 0.015 round the best, refitting each time.
5. Gate: middle distance under 1 sigma; a clear second plane exists (over 10 % of fine cells off
   the main plane by 3 sigma), otherwise the rule is not defined by the data and is not needed.
6. Compute `S`, `e`, `k`, `g`. Readings over 3 sigma off their line are misreads: flag them (0.3
   %, 6.3 % and 2.1 % in scans A, B and daylight). This is a free check no other step can do.
Files: new `crates/lumap-vision/src/relief/{mod,epipolar}.rs`; `homography.rs`; `scan/data.rs`
(keep it in `ScanData` and `scan.toml`, beside `lens`).
Needs: the map with bands. If stage three builds `F` and lens, use that one: there must be only
one.
Gives: flagged misreads to stage two, `F` and lens to stage three, relief to every step here.
Risk and fallback: camera almost at the projector, or one flat room: gate says no, then 8-number
planes as today (`scan-planes-fitted-properly`'s fit). Near the point `e`, when it lies in the
picture, relief is weak: its error says so by itself.
Done when: on a synthetic two-pinhole room with two planes, 8 px bands and 5 % misreads, the rule
is within 0.3 projector px and 95 % of misreads are flagged; a flat room is refused. On the wall:
the relief picture (grey by `k`) shows doors, frames and boxes as even tones.
Size: medium. Value: 5. Sure: 5.

The faults:

- **No geometry in the face finder [code].** A white box on a white wall is one face; a poster on
  a wall is several. `Facet::flatness` is the share of pixels that have a reading, not how flat
  anything is, yet it raises the score of a "Flat face".
- **Tolerances wider than the room's own depth [code, real].** In the three scans, 27 of the 36
  largest planes had another plane closer than 11.5 projector px over their own area, and 25
  closer than 9 px. Today's wall and step tests cannot tell those apart. (Some of the 36 are
  narrow strips.) With the camera 0.5 m from the projector and the wall at 2.5 m, 11.5 px is about
  6 cm of depth.
- **The lens fit assumes one flat wall [code].** `lens.rs` keeps every reading within 57 camera px
  of one plane (4.5 % of 1280), so in a room with relief it can take relief for lens bend.

The plan: One lens bend, from the whole room.

What: Replace the flat-wall lens fit by the one that makes *all* faces agree with the two-view
rule, and check it on the photo's long straight edges.
Why: The faults listed at the end. The bend is 25 to 30 px in the corner of the picture and 3 to 4
px halfway out [calc, k1 = 0.026 to 0.03], and lumap says there is none. Sides near the picture's
border cannot get within 2 px without it. Gain [real]: k1 of +0.026 to +0.035 in four scans, each
good to 0.0005 to 0.0015 by the fit's own count. A long wall corner became straighter by itself:
0.263 px off at k1 = 0, 0.193 at 0.028, 0.182 at 0.045. Stage four found 0.03 in its three scans
on its own.
How:
1. Fit the two-view rule and k1 together (`depth-for-every-reading`). k2, and a bend centre off
   the middle, only if they lower the misfit by more than chance (F-test at 1 %).
2. Plumb line: take photo edges over 150 px long with over 100 points; find the k1 that makes them
   straightest; weigh both answers. Differ by over 3 errors: keep the edges' one if there are
   three or more such lines in different parts of the picture, else the light's.
3. Keep `LensDistortion` as it is (same units), add `error` and `from`.
4. The projector's own bend: leave out. Look at what is left against the projector's position; a
   ring-shaped leftover over 0.5 px adds one number. I saw none at 0.2 to 0.6 px.
5. Use it everywhere a straight line or a plane is fitted.
Files: `lens.rs` (`fit_from_scan` becomes the fallback for a truly flat room), `scan/data.rs`
`lens`, `room3d.rs` `from_maps` (calls the old one today).
Needs: `depth-for-every-reading`. One flat wall: today's fit, but with bands, a
`the-phones-focal-length` px tolerance and Hartley scaling.
Gives: straight lines to stages four, five, seven, eight.
Risk and fallback: bend and focal trade off when the phone turned (0.03 to 0.05 in
`the-phones-focal-length`'s fit). Then fix it from here. Picture size or zoom changed: fit again.
Done when: a synthetic room with wall, side wall and box and k1 = 0.03 gives 0.030 +/- 0.003 where
today's says none; a flat wall still works; no bend stays no bend. On the wall: a 3 m corner edge
lies within 0.3 px of a straight line from end to end.
Size: small after stage four's. Value: 5. Sure: 5.

The faults:

- **The lens bend is missed [real].** A copy of `fit_from_scan` on two scans kept 140 of 172 and
  132 of 158 samples *though they lie on several faces*, and bending the lens changed the error
  from 18.10 to 18.09 and 17.18 to 17.15 px. So it answers "no bend". The depth of the room drowns
  it.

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
- Architecture Decision Record (ADR / Plans): docs/adr/NNNN-depth-for-every-reading.md -- document algorithmic trade-offs, coordinate/channel assumptions, and fallback paths when hardware or sensors differ.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
