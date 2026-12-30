---
updated: 2026-12-30
related: [index.md, 07-program.md, safety.md]
---
# Write the instructions

*Edit a small text file - ten minutes.*

**Note:** this Make pathway is planned and is not wired in the editor in lumap 0.17.1.

Edit the shader or recipe file directly inside the made thing's folder (`thing.toml` and its
accompanying text source) to fine-tune math, colour curves, and responses to lamps, music, and
people.

- **Works for**: looks, room effects, masks, games, and Wall apps.
- **Calibrated room geometry**: your file reads the same cleaned scan fields as built-in Room
  FX: `edges.distance`, `edges.outward_normal` (pointing onto open wall), `edges.projectable`
  (0 to 1 wall mask excluding unreached gaps and clutter), `edges.anchors` (0 to 1 shelves, ledges,
  and corners), `depth.relief`, and `depth.occluders` (0 to 1 obstacle silhouette).
- **Safety cannot be bypassed**: flash rate, large-area white cap, eye patches, and the 8 ms
  frame-time guard run outside your file ([Keeping made things safe](safety.md)).
- **Planned next**: connecting an external program ([Bring another program](07-program.md)).
