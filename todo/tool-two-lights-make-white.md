---
id: tool-two-lights-make-white
title: Set-up tool: Two Lights Make White, line up two projectors by colour
status: later
priority: 3
area: library
files: [crates/lumap-core/src/blend.rs, crates/lumap-vision/src/overlap.rs, crates/lumap-core/src/project/output.rs, crates/lumap-app/src/editor/panels/steps/content.rs]
depends: [library-patterns-become-light-and-set-up]
added: 2026-12-15
---
Kind: tool. Goes on: two whole projectors where they overlap. (Several projectors are a "later"
item on the to-do list, so this waits with them.)

Pitch: One projector draws in red and the other in cyan, and where they truly meet the lines turn
white.

The moment: One nudge and a whole grid of coloured ghosts snaps to clean white.

How it works: Red and cyan light add to white, so being out of line shows as two colours with no
explaining. A coarse cross gets you within 10 px. Then a comb, as on a caliper: thin red teeth 40
px apart and cyan teeth 41 px apart, so only one pair lines up fully and turns white, with its
neighbours fading to colour on both sides. Each pixel out of line moves the white one by a whole
tooth, 40 px, so one pixel can be read from the sofa; a mark shows where it should sit. The last
step fills the overlap: if it looks pink, the red projector is brighter there, and if blue, the
other one. Turn one down until it is white, and the brightness is even too. No camera or scan is
needed.

Settings: `Step` (cross / comb / brightness); `Which one moves` (left / right, default right).

Built from: two surfaces over the overlap, each with its own colour of the pattern; `suggest` in
`crates/lumap-core/src/blend.rs` and `crates/lumap-vision/src/overlap.rs` for where they overlap;
output brightness and `gain` in `crates/lumap-core/src/project/output.rs`.

Hard part: The soft edges already fading each projector would hide half the comb. Turn the blend
off while the tool is up and put it back after.

Done when: a test adds the two renders in linear light at shifts of 0, 1 and 3 px, and the whitest
tooth moves by 0, 40 and 120 px.

Size: small. Wow: 4.
