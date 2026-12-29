---
updated: 2026-12-29
related: [index.md, safety.md, ../developers/mcp.md]
---
# Step 7: Bring another program

*Connect another program you built - open ended.*

Use lumap's developer kits and live inputs (such as Spout, OSC, or the Wall app and game kits) to
send frames or interactive state from another program you wrote (for example TouchDesigner or a
custom script) into the same saved `MadeThing` door.

- **Works for**: looks, room effects, masks, games, and Wall apps.
- **Calibrated room geometry**: external programs use the same named fields as every other step,
  including `edges.outward_normal`, `edges.projectable`, `edges.anchors`, and `depth.occluders`,
  so content respects open projection wall, anchors, and occluders consistently.
- **Same room rules**: lumap still owns projection mapping, masks, blackout, and every limit in
  [Keeping made things safe](safety.md).
- **This is the top step**: there is no further step beyond bringing your own program.
