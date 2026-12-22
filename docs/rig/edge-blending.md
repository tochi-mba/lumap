---
updated: 2026-12-15
related: [test-patterns.md, colour.md, stage-view.md]
---
# Edge blending

Hide the seam where two projectors overlap.

Where two projectors overlap, each must fade out across the overlap so the light adds up to
one projector's worth.

1. Place both projectors ([Projectors and displays](projectors.md)) so their rectangles overlap on the desktop by the amount
   the projectors actually overlap on the wall.
2. Press **Suggest blends** in Rig's right panel (with no projector selected). lumap sets
   left/right (or top/bottom) blend widths from the overlap. Until two projectors are placed the
   button is greyed out, and hovering it says why: "Blends need two projectors that
   overlap. Add the second one, then choose the display of each here in Rig."
   With one projector the projector's *Edge blending* starts folded away.
3. In each projector's *Calibration*, set **Test pattern** to *Blend check (white)*: flat
   white, so any band or seam is the blend's fault. Adjust the widths and curves until the seam
   is invisible. The graph under the sliders has two lines across the overlap: *This projector, fading out* and
   *Its neighbour, fading in*. The line along the top is full brightness.
4. **Match the greys**: press *Match the greys* on both projectors (the grey steps pattern), then press
   `Alt+[` or `Alt+]` on the output shown in the canvas until the steps match across the seam.
   Press *Match the greys* again to take the steps away. The blend gamma is the projector's gamma; 2.2 is typical.

**From the scans.** Once two projectors are scanned, *Use measured blends* sets the widths for you: lumap
knows from the scans where the light of both lands on the wall.
