---
updated: 2026-12-22
related: [scan-details.md, edge-blending.md, ../design/corner-pin.md]
---
# Test patterns

Put a grid, colour bars or plain white on a projector while you set it up.

Test patterns are per projector, all in the one **Test pattern** picker: off, grid, crosshair,
colour bars, grey steps, blend check, checker and black. The choice is saved in the project and
never shown in show mode. A pattern reaches the wall through the projector's window; while
that is closed the inspector offers *Play the room on the wall*.

The patterns under *Set up* in the [content library](../design/library.md#light-and-set-up) are
another way to put one up for a moment: they are not saved, and `Esc` takes them off. Only one of
the two is up at a time: a pattern chosen here takes a Set up pattern off first.

## See whether the scan is true

*Fine grid from the scan*, also under *Set up*, draws thin lines about 20 projector pixels apart
through the projector's scan instead of in its own pixels. Put it on a flat wall and look at it
from where people sit:

- Lines that look straight mean the scan is good. A leaning projector still makes them fan out or
  slope, as it does with every picture; only bends count.
- Lines that wave, or that step sideways every few lines, mean the scan is off there by as much
  as the lines are: scan again.
- Something that stands in front of the wall shifts the lines that fall on it. That is the thing,
  not a fault of the scan.
- Black patches are where the camera read nothing.

Until the projector has a scan the tile is greyed out, says why, and has a button that scans. The
grid comes off like the other Set up patterns, and also when the projector gets another scan.

A scan takes a Set up pattern off before it starts, so it is never in the scan.
