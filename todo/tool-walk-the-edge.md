---
id: tool-walk-the-edge
title: Set-up tool: Walk the Edge, press when the light falls off and the outline is exact, with no camera
status: open
priority: 2
area: library
files: [crates/lumap-core/src/inset.rs, crates/lumap-session/src/outline_surface.rs, crates/lumap-session/src/state/pads.rs, crates/lumap-app/src/editor/panels/steps/content.rs]
depends: [library-patterns-become-light-and-set-up]
added: 2026-12-15
---
The hand-made way to a perfect edge, for when there is no camera or the scan could not read an
object. Keep it in step with what the scan's own edge finding does.

Kind: tool. Goes on: one surface.

Pitch: A line of light walks out of your object a pixel at a time, and the instant it falls off
the edge on to the wall behind, you press the button and lumap trims the surface there.

The moment: The line drops off the rim of the bowl and reappears half a metre away.

How it works: The object is lit a calm blue. One side at a time, a bright amber line starts inside
and steps outward, 4 px a step and then 1 px. Anything standing in front of the wall makes the
line jump sideways when it passes the edge, so wasted light shows itself. Two presses (out, then
back in) are averaged, and that side moves in. When every side is done it flips to proof: object
white, everything outside it amber; any amber on the object or white on the wall is what is still
wrong. With a camera, the jump is found for you. No scan or camera needed: your eyes and one
button.

Settings: `Safety rim` (0 to 10 px kept dark, default 2); `Speed` (slow / normal, default normal);
`Who watches` (me / camera, default me).

Built from: `crates/lumap-core/src/inset.rs`, which already moves chosen sides inward; the step
finding in `crates/lumap-session/src/outline_surface.rs`; controller buttons through
`crates/lumap-session/src/state/pads.rs`.

Hard part: Standing right beside the projector you see no jump, because its eye and yours are in
the same place. The first screen says "stand a step to the side". Flat things, like a poster, have
no jump either: there the line just leaves the paper, so it changes colour each step to make that
easy to see.

Done when: in the synthetic room, the camera mode lands within 2 px of the box's true edge on each
side; by hand on the rig, a bowl is trimmed in under a minute and Check glare finds no stray
light.

Size: medium. Wow: 4.
