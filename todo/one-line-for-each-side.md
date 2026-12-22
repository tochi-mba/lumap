---
id: one-line-for-each-side
title: Each side is one fitted line, with its error and its rivals
status: open
priority: 1
area: scan
files: [crates/lumap-vision/src/features/shapes.rs, crates/lumap-vision/src/find/mod.rs, crates/lumap-session/src/scan/data.rs, crates/lumap-session/src/scan/surface/mod.rs, crates/lumap-vision/src/align/measure.rs, .claude/skills/lumap-show/references/fitting.md, crates/lumap-vision/src/depth.rs, crates/lumap-vision/src/graycode.rs, crates/lumap-vision/src/features/prepared.rs]
depends: [one-clean-photo-in-true-light]
added: 2026-12-15
---

Two studies of one thing; build it once, in stage 5's files. Where they differ: no fitted
brightness curve unless the pairs prove one (on both real scans none fitted best), and expect
about 1.6 times less noise from adding the pairs, not 4.7.

The plan: One fitted line for each side, and the object chooses.

What: Find sides in the camera's own photo. For each side keep up to three lines that fit, then
pick the set that makes sense for the whole object. Run it by itself on everything the scan finds.
Why: Removes the faults listed at the end. The user notices that outlines sit on the real edges
without pressing *Snap to edges*, and that a door's side stops jumping to its moulding. The
skill's Python version of the fit reaches 0.13 to 0.55 px scatter on good sides [docs], against 5
to 15 px of sawtooth in the picture used now [docs].
How:
1. Take each found outline to camera pixels, and straighten the points with
   `LensDistortion::undistort`. Sample every pixel along 4 to 96 % of a side, 8 px each way,
   averaging over 3 px along the side.
2. At each sample keep **all** peaks of the gradient above 4 times the local noise, at most four.
   Store place, strength, direction of the step and width.
3. Vote: each peak votes for lines, given by the offset at the side's two ends, in 0.5 px boxes.
   Take the three best boxes that hold at least 40 % of the samples and are 1.5 px apart.
4. Refine each: total least squares with Tukey weights, scale from the median residual, up to five
   rounds. If a slow curve fits clearly better (the sum of squares falls by a third), mark the
   side as curved and hand it to the outline code.
5. Error of the line: from the fit, with the number of samples divided by 3, because neighbours
   share blur and compression blocks.
6. Choose for the object. With four sides and three lines each there are 81 sets. Score each set:
   support of its lines; same step direction all round, or a believable reason why not; agreement
   with the face's shape (opposite sides parallel and corners square in the face's own plane, as
   soft wishes only); agreement with the kind of edge (`every-edge-says-what-it-is`). Nested sets
   are kept as "frame" and "panel inside".
7. If the best set beats the next by too little, use the best one, mark the surface unsure, and
   keep the second. The close-up or proof pass can settle it.
8. Find sides nobody proposed: an ELSED-style walker, written again in Rust, over the same photo.
Files: new `crates/lumap-vision/src/side/{mod,peaks,vote,fit,choose}.rs`;
`crates/lumap-vision/src/features/shapes.rs` (ship `Line`); `crates/lumap-vision/src/find/mod.rs`;
`crates/lumap-session/src/scan/data.rs`; `crates/lumap-session/src/scan/surface/mod.rs` (the snap
button calls the same code); `crates/lumap-vision/src/align/measure.rs`.
Needs: better with `one-clean-photo-in-true-light`, `every-edge-says-what-it-is` and
`one-clean-photo-in-true-light`, but works alone on `camera.png`. With
`one-clean-photo-in-true-light` and `one-clean-photo-in-true-light` it covers the proof stage's
`sides-carried-by-their-owner` (one edge finder for both). Gives every later stage a line with its
error and its rivals.
Risk and fallback: cloth, plants and soft edges have no line: under 40 % support the side keeps
today's place and is marked. A wrong wish for squareness: the wish is dropped when the measured
lines fight it by more than 3 errors.
Done when: in a synthetic room with a door, two mouldings 12 px apart and 8 px of start error, 95
% of sides lie within 0.3 px of the true line and the right moulding wins in 95 % of rooms. On the
wall: after one scan the door, the box and the frame show outlines on their edges with no button
pressed.
Size: large (useful after steps 1 to 5). Value: 5. Sure: 5.

The faults:

- **It searches the wrong picture [code, docs].** `fitting.md` says never to trace the
  projector-space photo: its edges are sawtoothed by 5 to 15 px. All automatic finding,
  `SnapIndex` and `room_features` run on exactly that picture.
- **Corners are outline pixels, not crossings [code].** The code that fits a line to each side and
  crosses them (`fit_side`, `Line::intersect`) is marked `#[cfg(test)]`, so it is not in the
  product.
- **Snapping is by hand, four-sided only, and cannot turn a side [code].** It slides a side but
  keeps its rough direction. A side that starts 1 degree off stays 1 degree off.
- **The strongest edge wins [code].** No second candidate is kept. On the rig this latched onto
  the wrong moulding and the wrong rim of a bowl [docs].
- **The lens bend is known but not used for snapping [code].** A straight side then looks bowed.
  With a bend of -0.03, a 400 px side that is 250 px off centre bows 0.7 px [calc]. I found no
  saved bend value in the scans I looked at, so the real size is unknown.

The plan: The object's edge, measured once and well.

What: Find each side's true edge once, in linear light, from all the scan's photos together, and
keep its error and its rivals.
Why: This is the weak half today (0.3 to 0.6 px between two photos, 0.15 to 0.35 px of brightness
bias). Target: 0.15 px on clean edges.
How:
1. **Brightness curve for free.** A stripe photo plus its inverse must equal white plus black in
   linear light. Fit one gamma (then a 3-term curve) that makes this true over the lit pixels of
   the scan's 22 pairs. Until then use plain sRGB.
2. **A clean photo for free.** Each stripe pair adds up to a fully lit photo. Register the 22 sums
   to the white photo with ECC, scale their exposure and average them, with clipped pixels left
   out. If errors are independent the noise falls about 4.7 times [guess: compression errors may
   not be].
3. **Whole-side fit.** Straighten the lens, gather every pixel within 6 px of the side, order them
   by distance across it and fit `c2 + (c1 - c2) * Phi((e - u)/s)` plus a gentle slope each side
   by Gauss-Newton with a robust weight. The error of `e` comes from the fit.
4. **Rivals.** Keep up to three edges within 8 px with their strengths, whether each is a colour
   edge or a depth step (`depth.rs`), and which way it steps. `proof-light-with-a-code`'s code
   settles close calls: the real boundary is where the light stops being able to follow.
Files: new `crates/lumap-vision/src/edge_fit.rs`, `response.rs`; `graycode.rs` (hand over the pair
sums before dropping photos); `features/prepared.rs` (a linear version); `align/measure.rs`.
Needs: nothing. Every stage that snaps to edges should use it.
Risk and fallback: a wrong curve: if the sum rule still misses by over 5 %, use sRGB. A soft or
double edge fits badly: report a large error, keep the rivals, use today's edge.
Done when: on the bench, 90 % of clean sides within 0.15 camera px and no shift towards the dark
side over 0.05. On saved photos: two halves of the pairs agree within 0.15 px.
Size: medium. Value: 5. Sure: 4.

Stages 1 to 8, their order and who owns what are in docs/plans/one-scan.md. Marks: [code] read in
the source, [real] or [scan] measured on saved scans of one room with one phone and one projector,
[sim] a small simulation, [calc] worked out, [read] read in the paper, [docs] from the skill,
[found], [summary], [memory] and [guess] not checked. Check a [sim] or a [guess] before building
on it. Found on 2026-12-15.

## Added 2026-12-22 (todo review: as the code stands, UI/UX, done, split; read from the code, not run)

As the code stands. There is no `crates/lumap-vision/src/side/`. There is
`crates/lumap-vision/src/side_snap/` ("Snap to edges that does no harm": a side goes to an
edge only where the photo proves it, counts a line for less the further off it is, and
leaves a side alone when two lines are about as likely). That answers part of "the strongest
edge wins" for the button; read it first and build on it instead of beside it. `fit_side` is
in `crates/lumap-vision/src/features/shapes.rs`; `LensDistortion::undistort` in
`crates/lumap-vision/src/lens.rs`; the button "Snap to edges" in
`crates/lumap-app/src/editor/panels/steps/surface_shape.rs`.

UI/UX.
- What a person notices: after one scan the door, the box and the frame have outlines on
  their real edges with no button pressed, and a door's side no longer jumps to its moulding.
- "Snap to edges" stays where it is, in the surface's shape tools in Map, and calls the same
  code, so the button and the scan can never disagree.
- An unsure surface says so in words where it is listed and in its inspector: "Not sure
  which edge is the door's: the frame or the leaf. Click to see the other." with the second
  choice one click away. The close-up or the proof pass can settle it; say which was used.
- A side with no line (cloth, a plant) keeps its place and is marked "Soft edge: left where
  it was".
- Snapping by the button is one undo step, as today.
- A scan never starts during a show, and this adds nothing that could: the only light it puts on the projector is the scan's own patterns, and blackout ends them.
- The marks are words and shapes, not colour alone; the second choice is reached by
  keyboard.
- Words to update: `docs/rig/scan.md`, `docs/rig/alignment.md`,
  `docs/reference/troubleshooting.md` ("The outline sits on the wrong edge"),
  `.claude/skills/lumap-show/references/fitting.md`, `CHANGELOG.md`.

Done looks like: the numbers on the bench (`crates/lumap-vision/src/scan_bench/`, `cargo xtask scan-bench`), and the way a person reaches it by a scan run through the session with the made-up camera (beside `crates/lumap-session/src/scan/session_tests.rs`), not by a struct filled in by hand. Every "On the wall" line above is a card in `tryout/`, never a claim. A UI test presses "Snap to edges" on a surface in the made-up
room and finds its sides on the true lines, and one for the "other edge" click.

Split when taken (the to-do says large, useful after steps 1 to 5). Two plans share this
file:
1. Steps 1 to 5 of the first plan: samples, peaks, votes, the refined line and its error,
   for one side.
2. Steps 6 and 7: the object chooses among its sides' lines; unsure is kept with its rival.
3. Step 8: the walker that finds sides nobody proposed.
4. The second plan ("The object's edge, measured once and well"): the fit in linear light
   from all the scan's photos, after `one-clean-photo-in-true-light`.

## Docs & ADRs to update

- User documentation pages:
  - `docs/plans/one-scan.md` -- already named in task; update behavior and examples to match final code.
  - `docs/rig/scan.md` -- room scan workflow, aiming, and user recovery prompts.
  - `docs/rig/alignment.md` -- alignment check and post-bump realignment behavior.
  - `docs/reference/troubleshooting.md` -- add symptoms, diagnostic hints, and recovery steps for new failure/fallback states.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): docs/adr/NNNN-one-line-for-each-side.md -- document algorithmic trade-offs, coordinate/channel assumptions, and fallback paths when hardware or sensors differ.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` (under 0.16.1) -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
