---
id: one-clean-photo-in-true-light
title: One clean photo, in true light, for every edge to be measured on
status: open
priority: 1
area: scan
files: [crates/lumap-vision/src/graycode.rs, crates/lumap-vision/src/features/prepared.rs, crates/lumap-vision/src/align/measure.rs, crates/lumap-session/src/scan/data.rs, crates/lumap-vision/src/shift.rs, crates/lumap-session/src/scan/workers.rs, crates/lumap-session/src/scan/store.rs]
depends: []
added: 2026-12-15
---
The photo puts strong edges up to 0.9 px too far to the dark side, and no number of photos removes
that. One shift for the whole picture is not enough when adding the pairs: use the field of
hold-the-picture-still once it exists, and until then only pairs that did not slide.

The plan: Measure edges in true light.

What: Undo the camera's brightness curve before looking for an edge, and learn that curve from the
scan itself.
Why: Removes the faults listed at the end. The pull was 0.90 px on a saved scan and up to 0.85 px
in simulation, so up to about 3 projector px. Bright objects come out too big on every side and
dark ones too small, so light spills onto the wall behind a white box. The proof stage cannot find
it, because its target edge is pulled the same way.
How:
1. **The swap test.** At a stripe's edge on evenly painted places, find the steepest place in the
   stripe photo and in its inverse. With a true curve the two agree. Half the distance between
   them is the pull. It needs no target, works in every scan with enough bright, even paint, and
   measures exactly what matters.
2. Curve: increasing, 8 straight pieces, from 0 at level 0 to 1 at level 255. Make `g(P) + g(Q) =
   g(W) + g(B)` true for stripe P, inverse Q, white W and black B, at pixels where P and Q both
   lie between 20 and 80 % of the way from black to white. That is a small least squares problem
   with a light wish for smoothness. Correct each photo's exposure first (stage one).
3. **Only those half-lit pixels count.** Where a pixel is fully lit in one photo and dark in the
   other, P equals W and Q equals B, so the sum is right for *every* curve. A test over all lit
   pixels, like the one in stage one that preferred no curve at all, therefore says little about
   the curve: raising the exponent mainly magnifies the spread that is there for other reasons.
4. Choose the strength of the curve that brings the swap test nearest to zero. If steps 2 and 4
   disagree by more than 0.2 px, trust the swap test.
5. Work in `f32` from photo to gradient. Give the limits in multiples of the noise, not in grey
   levels. Leave out pixels above 245.
6. Keep the curve and the remaining pull in the scan file, and add the remaining pull to each
   side's error.
Files: new `crates/lumap-vision/src/response.rs`; `crates/lumap-vision/src/graycode.rs` (hand the
photos over before they are dropped); `crates/lumap-vision/src/features/prepared.rs` (an `f32`,
linear version); `crates/lumap-vision/src/align/measure.rs`;
`crates/lumap-session/src/scan/data.rs`.
Needs: exposure correction from stage one. Gives true light to every stage that snaps, and to the
colour stages.
Risk and fallback: phones may treat parts of a picture differently. Run the swap test in a 4x3
grid. If it varies by over 0.3 px, use local strengths. With under 200 usable edges use the curve
2.2, which halved the pull here, and say so.
Done when: in a synthetic room with an unknown curve and sharpening, the median error of strong
sides is under 0.1 px, and white and black boxes of equal size measure equal within 0.2 px. On
saved scans: the swap test reads under 0.15 px. On the wall: a white box has no bright rim on the
wall behind it.
Size: small. Value: 5. Sure: 4.

The faults:

- **Edges are measured in the camera's bent brightness [code, scan, sim].** See the next table.
  `features/prepared.rs` also rounds its blurred picture back to 8 bits, so a cleaner average
  would be lost, and it uses brightness only, so two paints of equal brightness have no edge.

The plan: One clean photo from the stripes.

What: Add every stripe photo to its inverse as it arrives, line the sums up and average them. Two
quieter photos come out for free: the room fully lit, and the room under direct light only.
Why: lumap takes 44 photos and throws them away. Two halves of them agree on an edge to 0.07 and
0.10 px (median) on two saved scans, while one white and black pair was 0.25 and 1.1 px off the
average. Faint sides gain most: spread 0.20 to 0.06 px and slant 0.6 to 0.1 px [sim]. Three frames
taken in a row can share the codec's mistakes. Photos of different patterns share fewer. Stage one
found only 10 to 12 % less noise for strong edges. That does not conflict: the gain is in place,
on faint sides, and in undoing camera movement.
How:
1. In `Decoder`, keep running `f32` sums in colour: P + Q in true light after exposure correction,
   and |P - Q| for the pairs whose stripes are 16 to 64 projector px wide.
2. For each pair measure a shift against the first with `shift.rs`, made finer by least squares on
   the gradient. Under 0.1 px ignore it, up to 4 px undo it, above that leave the pair out. Keep
   the list: it is the record of the camera's movement during the scan.
3. Leave out the brightest and darkest of the 22 at each pixel, then average. Count clipped photos
   for each pixel. A clipped pixel looks harmless in an average, so it stays marked.
4. Direct light is the largest |P - Q|. Edges that are in the full photo and not in this one are
   reflections or bounced light.
5. Save `clean.png` (16 bit, colour) and `direct.png`. Old scans without them use `camera.png`.
Files: `crates/lumap-vision/src/graycode.rs`; new `crates/lumap-vision/src/clean.rs`;
`crates/lumap-vision/src/shift.rs`; `crates/lumap-session/src/scan/workers.rs`, `data.rs` and
`store.rs`.
Needs: exposure correction. Gives a better picture to `one-line-for-each-side`,
`every-edge-says-what-it-is`, `corners-from-crossings`, `stubborn-sides` and the proof stage.
Risk and fallback: a person walks through: a pixel whose sums disagree falls back to its median,
which needs a few of the sums kept. Memory is about 45 MB at 1280x720 in colour for the running
sums.
Done when: in the synthetic room with new noise and compression in every photo, the spread of
faint sides falls at least to half of one photo's. On saved photos: two halves agree within 0.1 px
(median) and 0.3 (worst tenth).
Size: medium. Value: 4. Sure: 4.

Stages 1 to 8, their order and who owns what are in docs/plans/one-scan.md. Marks: [code] read in
the source, [real] or [scan] measured on saved scans of one room with one phone and one projector,
[sim] a small simulation, [calc] worked out, [read] read in the paper, [docs] from the skill,
[found], [summary], [memory] and [guess] not checked. Check a [sim] or a [guess] before building
on it. Found on 2026-12-15.

## Added 2026-12-22 (todo review: UI/UX and the test's way in; read from the code, not run)

The note of 2026-12-20 above already says what exists and how to split it; this adds only
what a person sees.

UI/UX. No new control.
- What a person notices: a white box no longer has a bright rim on the wall behind it, and
  faint sides sit where the real edge is.
- One sentence, when the fallback curve is used ("With under 200 usable edges use the curve
  2.2 ... and say so"): it belongs in the scan's details on the done page, in plain words:
  "This room has few clear edges, so lumap guessed how your camera sees brightness. Edges
  may be up to a pixel off." Nothing is said when it went well.
- A scan takes no longer and shows nothing new on the wall: the clean photo comes from
  photos the scan takes anyway.
- Old scans without `clean.png` keep working from `camera.png`, silently.
- A scan never starts during a show, and this adds nothing that could: the only light it puts on the projector is the scan's own patterns, and blackout ends them.
- Words to update: `docs/rig/scan.md` (one line under what a scan keeps),
  `docs/plans/one-scan.md`, `CHANGELOG.md`.

Done looks like: the numbers on the bench (`crates/lumap-vision/src/scan_bench/`, `cargo xtask scan-bench`), and the way a person reaches it by a scan run through the session with the made-up camera (beside `crates/lumap-session/src/scan/session_tests.rs`), not by a struct filled in by hand. Every "On the wall" line above is a card in `tryout/`, never a claim. The curve and the remaining pull are read back from the scan
file on disk in a test, since that file is the way the later stages get them.

## Docs & ADRs to update

- User documentation pages:
  - `docs/plans/one-scan.md` -- already named in task; update behavior and examples to match final code.
  - `docs/rig/scan.md` -- room scan workflow, aiming, and user recovery prompts.
  - `docs/rig/alignment.md` -- alignment check and post-bump realignment behavior.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-one-clean-photo-in-true-light.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` (under 0.16.1) -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.

Note (2026-12-20, claude/lumap-todos-1f7576): Audited 2026-12-20, nothing built for either plan. Split it. Plan A (true light): needs a new lumap-vision response.rs (swap test, 8-piece curve from half-lit pixels, 4x3 grid, fallback to 2.2 under 200 edges), f32 linear buffers in features/prepared.rs, align/measure.rs, a sharpening camera in studio.rs for the Done-when test, and the curve saved in scan/data.rs. exposure.rs and Scan.noise already exist. Plan B (clean photo): Decoder keeps 8-bit luma only; needs running f32 colour sums, a new clean.rs, a 16-bit colour saver in scan/store.rs, and a per-pair shift list (verify.rs keeps one running camera_shift today). graycode.rs is 913 lines and shift.rs 998: new code goes in new files.
