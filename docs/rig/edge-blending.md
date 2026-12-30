---
updated: 2026-12-30
related: [test-patterns.md, colour.md, stage-view.md, ../design/design-on-the-room.md, ../design/whole-room.md]
---
# Edge blending

Hide the seam where two or more projectors overlap, side by side or stacked vertically.

Where two or more projectors overlap, the wall gets their light twice. Each one fades out across
the overlap so that together they give one projector's worth.

**Before you start:**

- Two or more projectors in Rig, each on its display ([Projectors and displays](projectors.md)).
- Their pictures overlap on the wall (horizontally or vertically). As a rule of thumb, a tenth of
  the picture or more is easiest.

## Blend overlapping projectors

1. In Rig, click an empty place so that no projector is selected.
2. Press **Suggest blends** in the right rail. lumap sets how wide each projector fades. If both are scanned,
   press **Use measured blends** instead: lumap then knows where both land on the wall.
3. Click the first projector. Under **Calibration**, set **Test pattern** to **Blend check (white)**. Do
   the same for the second.
4. Open **Edge blending**, and change the width of the edge that overlaps until the bright band is gone. If a
   band stays, try another curve beside the width: "Smooth", "Straight" or
   "Soft".
5. Press **Match the greys** on both projectors. Grey steps go up.
6. Press `Alt+[` or `Alt+]` until the steps match across the seam. The keys change the projector shown in
   the canvas.
7. Press **Take it away** on both projectors.

**You should see:** flat white across the overlapping projectors, with no band and no dark line.

| Left projector, right edge blended | Right projector, overlap and mask |
| --- | --- |
| ![Left projector output with a blended right edge.](../images/left.png) | ![Right projector output showing the matching overlap and a feathered mask.](../images/right.png) |

The graph under the widths has two lines across the overlap: **This projector, fading out** and
**Its neighbour, fading in**. The line along the top is full brightness.

| Setting | Range | Start with |
| --- | --- | --- |
| Width of an edge | 0 to 0.5 of the picture | What **Suggest blends** gives |
| **Blend gamma** | 1 to 3 | 2.2 |

**If it goes wrong:**

- **Suggest blends** is greyed out: it needs two projectors, each on a display. Hover over it to read why.
- The **Edge blending** section is folded: with one projector it starts that way. Click its heading.
- [A seam shows where two projectors overlap](../reference/troubleshooting.md#a-seam-shows-where-two-projectors-overlap)

<details>
<summary>How it works</summary>

**Suggest blends** goes by how the projectors lie in [Stage view](stage-view.md). Where their pictures
overlap there, the width is that overlap. Where two displays stand edge to edge, each gets a soft edge of
12 % on the side that faces the other. **Use measured blends** goes by the scans, and so by where the light
really lands.

The blend gamma is the projector's own gamma, the way it turns a number into light.

</details>
