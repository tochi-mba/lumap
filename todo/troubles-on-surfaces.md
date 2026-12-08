---
id: troubles-on-surfaces
title: Tie scan troubles and focus to surfaces, and warn in the Content step
status: open
priority: 1
area: scan
files: [crates/lumap-app/src/editor/scan/surface.rs, crates/lumap-vision/src/trouble.rs]
depends: []
added: 2026-12-08
---
A scan's troubles (blurred, clipped, washed) are camera rectangles and a surface's focus is
only in the lab's state, so nothing stopped a clock being put on a box out of the projector's
focus. Give each surface the troubles it overlaps and its focus (`scan::surface::seen`), and
have the Content step (and the show maker) warn before text, clocks or thin lines go on a soft
surface: "box is out of focus: no text or thin lines".

Done: the inspector shows it, the show maker keeps text off soft surfaces, UI tests read the
warning through the accessibility tree.
