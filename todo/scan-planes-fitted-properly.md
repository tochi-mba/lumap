---
id: scan-planes-fitted-properly
title: Flat faces are fitted properly, and every file agrees where a pixel's middle is
status: open
priority: 1
area: scan
files: [crates/lumap-vision/src/graycode.rs, crates/lumap-vision/src/homography.rs, crates/lumap-vision/src/screen.rs, crates/lumap-vision/src/lens.rs, crates/lumap-vision/src/correspondence.rs, crates/lumap-vision/src/outline.rs, crates/lumap-vision/src/depth.rs, .claude/skills/lumap-show/references/fitting.md]
depends: []
added: 2026-12-15
---
Do this before anything else in the scan that fits a plane. The half pixel is one change with one
test: `AxisReading::coord` adds 0.5 too much, `Correspondence::sample` and `ProjectorMap::sample`
round where they should floor, and `screen.rs` and `lens.rs` put the middle elsewhere.

The plan: Fit planes properly, and one pixel convention (do this now).

What: Repair `homography::fit`, use the band everywhere, agree where a pixel's middle is.
Why: The faults listed at the end. Every feature that fits a plane improves at once: main wall,
Square to object, alignment, lens. Gain: corners of a 90 px patch from 7.8 to 1.0 projector px
[sim]; the half pixel is 1.5 projector px where screen and lens code meet the rest [code].
How:
1. Shift and scale both point sets first (mean 0, middle distance 1.4), solve, undo.
2. Repeat 3 times dividing each equation by the previous denominator, so real distance is
   minimised.
3. Weights `1 / sigma_p^2` from the band; a reading is "on" within half its band plus 2 px.
4. `ransac`: draw the four points from one neighbourhood half of the time; refit in rounds.
5. Drop values shared by over 30 camera pixels in one place, `Correspondence::clean`, used by all.
6. Pixel `i` has its middle at `i + 0.5` in `screen.rs` and `lens.rs`; `sample` floors.
7. `face_with_lens`: use all readings under the outline, not 256 samples.
Files: `homography.rs`, `correspondence.rs`, `screen.rs`, `lens.rs`, `outline.rs` (`local_map`),
`square.rs`, `depth.rs`.
Needs: nothing. Gives: the fallback for `depth-for-every-reading` and
`planes-that-count-themselves`.
Risk and fallback: thresholds tuned to the old error may need new values; tests show which.
Done when: a test with 8 px bands in a 90 px patch gives corners under 1.5 px (today 7.8); a
one-pixel checker test passes through `invert`, `screen` and `lens` with no offset. On the wall:
Square to object on small boxes stops jumping.
Size: small. Value: 4. Sure: 5.

The faults:

- **Coarse readings count like fine ones [code, real].** `Correspondence::band` says how wide the
  stripe was that a reading is the middle of. In scan A, 49 % of readings are bands 32 px wide or
  more and 13 % are 256 px wide. `wall_with_lens`, `lens::fit_from_scan` and `outline::local_map`
  (so `depth::steps` and the alignment check) never look at it. The rule in `fitting.md`, drop any
  value shared by more than 30 camera pixels, was never moved into the app.
- **The plane fit is numerically weak [code, sim].** `homography::fit` uses raw pixels and
  minimises a quantity that is not distance. With 200 readings of 8 px bands in a 90 px patch its
  corners were 7.8 px off (middle); the same 8 numbers fitted properly were 1.0 px off.
- **Half a pixel between modules [code].** `Correspondence::invert` and `local_map` put camera
  pixel 10 at 10.5. `screen.rs` and `lens.rs` put it at 10.0. That is 0.5 camera px (1.5 projector
  px): half the accuracy target. Also `ProjectorMap::sample` rounds where `invert` floors, a
  further half projector pixel.

Stages 1 to 8, their order and who owns what are in docs/plans/one-scan.md. Marks: [code] read in
the source, [real] or [scan] measured on saved scans of one room with one phone and one projector,
[sim] a small simulation, [calc] worked out, [read] read in the paper, [docs] from the skill,
[found], [summary], [memory] and [guess] not checked. Check a [sim] or a [guess] before building
on it. Found on 2026-12-15.
