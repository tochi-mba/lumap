---
id: library-patterns-become-light-and-set-up
title: Patterns & Solids becomes two groups, Light and Set up, and light stops ending in a hard edge
status: open
priority: 2
area: library
files: [crates/lumap-app/src/editor/panels/steps/content.rs, crates/lumap-app/src/editor/panels/steps/content_drop.rs, crates/lumap-app/src/editor/outputs_paint.rs, crates/lumap-sources/src/lib.rs]
depends: []
added: 2026-12-15
---
Split the section into Light (White and the solids move here) and Set up (Grid, Colour bars,
Checker and Grey ramp move here). Each tile carries a small "one surface" or "whole projector"
tag.

White ends in a hard edge, which draws the projector's rectangle on the wall. Give the solids
Warmth (1800 to 6500 K, default 3000) and Soft edge (0 to 40 % of the short side, default 15).

A tool must not eat the show. Today a click on a pattern tile replaces the content of the selected
surface, or of every surface (apply_tile_to_surfaces). Tools go up over the show and come down
with one click, leaving what they learned behind: the tool stage. It takes a controller, the
keyboard or the phone remote as its buttons, and hands back one saved result as one undo step.
Editor::scan_pattern and paint_pattern already draw a picture pixel for pixel over a projector's
window; tools use that path, and never in show mode. Library patterns are 1024 px squares bent
through a surface, so they can never be exact to the pixel.

Done when: a tool tile shows its pattern over a running show and a second click brings the show
back unchanged (test); a white with a soft edge renders to black before its border; the panel
shows the two groups.
