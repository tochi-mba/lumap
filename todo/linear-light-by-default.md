---
id: linear-light-by-default
title: Decide whether new shows mix in linear light, after seeing it on the wall
status: later
priority: 3
area: render
files: [crates/lumap-core/src/project/output.rs, crates/lumap-render/src/software.rs]
depends: []
added: 2026-12-15
---
Split from overhaul-p8-linear-gpu-render-graph. Mixing in linear light (Rgba16Float composite) is done and tested against the software renderer, as a switch on each projector that is off: it makes a surface at opacity 0.3 come out at 58 percent of full code instead of 30, so switching it on for everybody would change every show already tuned on a wall. What is left needs a person at the wall: compare crossfades, soft masks and the ambient pieces with the switch on and off, measure the frame time on the integrated Intel card with it on (the composite takes twice the memory bandwidth), and then decide whether new shows start with it. If so, only new ones: opened shows keep what they were made with.

Note (2026-12-15, angry-hermann): Seen in drawn pictures: over black a soft mask's edge is harder with the switch on (the fade reaches half its brightness sooner), over white it is softer. If that shows on the wall, fade the mask by what the eye sees and mix the rest in linear light.
