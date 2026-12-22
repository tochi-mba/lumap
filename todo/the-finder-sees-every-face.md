---
id: the-finder-sees-every-face
title: The scan finds the faces it now misses: six drawn ones in ten
status: open
priority: 1
area: scan
files: [crates/lumap-vision/src/scan_bench/score.rs]
depends: []
added: 2026-12-22
---
cargo xtask scan-bench, rooms 1 to 40, on 2026-12-21: with a phone camera the finder outlines 39.1 % of 128 faces that are large, in sight and lit, 57.8 % with a perfect camera, and leaves 21 false sides a room. Sides it does find are good (middle error 0.38 camera px). So finding is the weak half, not placing. A guess to check first: grouping by colour breaks on pale paint and uneven light. First make sure the bench is fair: look at ten missed faces by eye and say why each was missed. Then fix the largest cause, and give the table before and after with the same rooms.

## Docs & ADRs to update

docs/plans/one-scan.md.
