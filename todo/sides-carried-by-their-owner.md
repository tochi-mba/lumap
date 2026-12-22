---
id: sides-carried-by-their-owner
title: A box's side is carried by the box's own readings, never the wall's behind it
status: open
priority: 1
area: scan
files: [crates/lumap-vision/src/correspondence.rs, crates/lumap-vision/src/outline.rs, crates/lumap-vision/src/graycode.rs, crates/lumap-vision/src/lens.rs, crates/lumap-vision/src/homography.rs, crates/lumap-session/src/outline_surface.rs]
depends: [one-line-for-each-side]
added: 2026-12-15
---

The plan: Carry each side with its owner's readings only.

What: Take a side from camera to projector with the face it belongs to, as a line, and never with
readings from across the edge. Fix the half-pixel slips on the way.
Why: Removes the faults listed at the end. If the object and the wall behind differ by 30
projector px at a step, one plane through both is wrong by up to about 15 [calc]. The user sees
fewer dark gaps and less spill at boxes, shelves and lamps, and the 4 px safety pull can go
wherever the side is measured.
How:
1. Who owns a side: at a step, the nearer thing; at a fold, either face; at a paint edge, the
   plane itself.
2. For a flat owner: fit H from its readings inside the outline, 2 px in from the side, in
   lens-straightened points, with Hartley scaling and robust weights. Weight each reading by its
   band: its error is the band width divided by 3.5.
3. Carry the line, not its points: `l' = H^-T l`. The whole side then shares one error instead of
   50 small ones. Carry its error the same way.
4. For a curved owner: a one-sided fit, quadratic, Tukey weights, only readings with the owner's
   label, and reach out past the last reading by at most 1.5 times the fitted radius. Beyond that,
   mark unsure.
5. Check: the object's last readings must lie inside the carried side, and the wall's first ones
   outside it. If more than 10 % do not, the owner is wrong: try the other, then mark.
6. Pixel centres: `floor()` in both `sample` functions, no extra 0.5 in `coord`, and +0.5 in
   `lens::fit_from_scan`. All in one change with one test, because some of them cancel today.
7. `depth::steps` and the median filter in `correspondence.rs` should not smooth across a labelled
   step.
Files: new `crates/lumap-vision/src/side/carry.rs`; `crates/lumap-vision/src/outline.rs`
(`local_map`, `corrected`); `correspondence.rs`, `graycode.rs`, `lens.rs` and `homography.rs`
beside it; `crates/lumap-session/src/outline_surface.rs` (`GUARD` only where the side was not
measured).
Needs: face maps from the planes stage; kinds from `every-edge-says-what-it-is`. Gives the fitting
stage sides in projector px with an error.
Risk and fallback: an owner with under 30 readings, such as a black or shiny object: use
`outline-from-the-shadow`, else today's map with the guard, marked unsure.
Done when: a flat synthetic wall shows a median error under 0.05 px going to the projector and
back; a box 30 cm in front of a wall has its sides within 1 projector px, where the two-sided map
misses by more than 5. On the wall: no light from the box's side lands on the wall.
Size: medium. Value: 5. Sure: 5.

The faults:

- **The map is averaged across steps [code].** `outline::local_map` fits one plain plane to all
  readings within 14 px, on both sides of the edge, with no outlier rejection. At a step the
  answer lies between the object and the wall. `GUARD` then pulls such sides in by 4 projector px
  to hide it.
- **Half-pixel slips [code].** Pixel centres are stored at +0.5, but `Correspondence::sample` and
  `ProjectorMap::sample` use `round()`, which picks the next pixel where `floor()` is meant.
  `AxisReading::coord(true)` adds another 0.5 to a coarse band whose middle is already right. Some
  of this cancels in one direction of use and not in the other. The size is about 0.5 px, or 1.5
  projector px.

Stages 1 to 8, their order and who owns what are in docs/plans/one-scan.md. Marks: [code] read in
the source, [real] or [scan] measured on saved scans of one room with one phone and one projector,
[sim] a small simulation, [calc] worked out, [read] read in the paper, [docs] from the skill,
[found], [summary], [memory] and [guess] not checked. Check a [sim] or a [guess] before building
on it. Found on 2026-12-15.

Review 2026-12-22 (list review): the sections from here to the docs list were added to complete the task; the text above is unchanged.

## Paths (checked by grep 2026-12-22)

`crates/lumap-vision/src/outline.rs`, `graycode.rs`, `crates/lumap-session/src/outline_surface.rs` exist as named. `side/carry.rs` is new. Check `correspondence.rs`, `lens.rs` and `homography.rs` are still beside `outline.rs` before starting (there is a `correspondence_tests.rs` in `crates/lumap-vision/src/`).

## UI/UX

No new control and no new words. What a person sees after the next scan: surfaces on things that stand off the wall (a box, a shelf, a lamp) reach their real edges, with no dark gap inside and no light spilling onto the wall behind. A side lumap could not measure is still pulled in by the guard and is marked unsure in words where found things are listed, as today.

Old shows are not changed: surfaces already made keep their corners. Only a new scan or a new *Snap to edges* uses the new sides. Say that in the CHANGELOG under Changed, so nobody expects an old show to move.

The half-pixel fix shifts every reading a little: goldens for scans and any saved numbers in tests will change. Change them in the same change, with the reason in the commit. Guide: `docs/rig/scan-details.md` if it describes the 4 px pull. A try-out card for "no light from the box's side lands on the wall".

## Test that drives the real way in

Besides the synthetic figures: a whole fake scan of the bench's box 30 cm in front of a wall (`cargo xtask scan-bench` rooms, see scan-bench) ends with the box's surface sides within 1 projector px.

## Docs & ADRs to update

- User documentation pages:
  - `docs/plans/one-scan.md` -- already named in task; update behavior and examples to match final code.
  - `docs/rig/scan.md` -- room scan workflow, aiming, and user recovery prompts.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): docs/adr/NNNN-sides-carried-by-their-owner.md -- document algorithmic trade-offs, coordinate/channel assumptions, and fallback paths when hardware or sensors differ.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` (under 0.16.1) -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
