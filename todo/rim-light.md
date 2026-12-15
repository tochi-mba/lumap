---
id: rim-light
title: Light that spills past an edge is found and pulled in
status: open
priority: 2
area: scan
files: [crates/lumap-app/src/editor/scan/align/run.rs]
depends: [the-proof-pass]
added: 2026-12-15
---
The plan: Rim light: the spill a viewer would see.

What: Light only a thin band just inside each finished outline, in dashes, then in the opposite
dashes. Anything dashed that shows up off the object is light escaping past its edge.
Why: A side can measure right and still throw a bright line on the wall behind. That is what
people notice. Nothing looks for it in the loop today.
How: band 12 projector px deep, dashes 12 px long. `D = |D1 - D2| / (white - black)` in linear
light is direct light only: bounced light is nearly equal in both photos and cancels. Ignore what
lies within 2.5 blur widths of the object. Group the rest, trace each spot to projector pixels by
the scan, and so to a side and a place along it. Width in projector px, and in mm by the wall's
scale. Pull that side in by its spill plus 1 px, and check once more (two photos). Where the trace
fails, the side is the one whose dashes match.
Files: new `crates/lumap-vision/src/align/spill.rs`; `glare.rs` keeps its own job;
`editor/scan/align/run.rs`.
Needs: `the-proof-pass`. Gives `proven-score` its last test.
Risk and fallback: gloss mirrors dashes sharply: a spot that does not shrink when the side is
pulled in is a reflection; say so and stop pulling. Spill the camera cannot see stays unknown
(`margins-that-know-why`).
Done when: in bench rooms a side 3 projector px too wide at a depth edge is found 95 % of the
time, and rooms with bounced light but no spill raise no alarm in 95 %. On the wall: no bright
line beside a box in the reveal.
Size: medium. Value: 4. Sure: 4.

Stages 1 to 8, their order and who owns what are in docs/plans/one-scan.md. Marks: [code] read in
the source, [real] or [scan] measured on saved scans of one room with one phone and one projector,
[sim] a small simulation, [calc] worked out, [read] read in the paper, [docs] from the skill,
[found], [summary], [memory] and [guess] not checked. Check a [sim] or a [guess] before building
on it. Found on 2026-12-15.
