---
id: exposure-solve-gains-in-dim-rooms
title: Exposure solve gives degenerate gains in dim rooms
status: open
priority: 2
area: scan
files: [crates/lumap-vision/src/exposure.rs]
depends: []
added: 2026-12-21
---
Found 2026-12-21 with the reading-error bench. In its dim rooms (swing 30 or 15 levels: rooms 2, 4, 5, 8, 10, 11) exposure::solve returns gains of 0.22 to 0.39 for the white and stripe photos while black stays at 1.0, although the true gains are within 1 % of 1. It is a valid sum-rule solution, so units stay consistent within the stripe photos, but the scan's noise figure comes out 2.5 to 3.7 times the real noise and black is scaled differently from the rest (graycode.rs about 276-303). Pin the solve to a physical scale (anchor the white/black ratio or regularise the gains towards 1) and test the gains on these rooms.

## Docs & ADRs to update

- CHANGELOG.md if a person would notice; the page that describes it.
