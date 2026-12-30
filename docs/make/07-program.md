---
updated: 2026-12-30
related: [index.md, safety.md, ../developers/mcp.md]
---
# Bring another program

*Connect another program you built - open ended.*

Use lumap's developer kits and live inputs (such as Spout, OSC, or the game and companion kits) to
send frames or interactive state from another program you wrote (for example TouchDesigner, Unity,
Godot, or a custom script).

- **Available today in 0.17.1:** see [Build on lumap](../developers/build-on-lumap.md) for Spout
  live input, the game kit, the film kit, OSC, MCP, and the companion API.
- **Works for**: looks, room effects, masks, games, and Wall apps.
- **Calibrated room geometry**: external programs share the same cleaned scan fields
  (`edges.outward_normal`, `edges.projectable`, `edges.anchors`, and `depth.occluders`) so content
  respects open projection wall, anchors, and occluders consistently.
- **Same room rules**: lumap still owns projection mapping, masks, blackout, and every limit in
  [Keeping made things safe](safety.md).
