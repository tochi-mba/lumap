---
id: multi-projector-black-level-and-match
title: Three projectors side by side: black-level lift outside the overlaps, camera-measured colour match, and a three-output test
status: open
priority: 2
area: render
files: [crates/lumap-core/src/blend.rs, crates/lumap-core/src/project/output.rs, crates/lumap-render/src/software, crates/lumap-render/src/shaders]
depends: []
added: 2026-12-14
---
The user plans three projectors side by side on one wall. Edge blending and Suggest blends cover the fades, but: (1) there is no black-level compensation, so in dark scenes each overlap strip is brighter than the rest (two blacks add up): add a per-output black lift applied outside the overlaps (oracle and shader together, a parameter address, a test pattern to set it by eye); (2) colour and brightness between projectors are matched only by eye: offer a camera-measured match after a scan (grey steps and colour bars through the hub's one camera stream) that proposes brightness, gamma and white balance per output, as a suggestion the user accepts; (3) the demo, goldens and UI tests only use two outputs: add a three-in-a-row golden case (the middle output blends on both edges), a suggest_all test for three, and a UI test that Suggest blends sets both seams. Done: a three-output golden matches the oracle, a dark frame is even across the seams with the lift set, and the manual's blending chapter covers three in a row.
