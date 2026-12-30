---
updated: 2026-12-29
related: [index.md, 07-program.md, safety.md]
---
# Write the instructions

*Edit a small text file - ten minutes.*

Edit the shader or recipe file directly inside the made thing's folder (`thing.toml` and its
accompanying text source). Blocks opened from [Build from blocks](05-blocks.md) land here cleanly so you can
fine-tune math, colour curves, and responses to lamps, music, and people.

- **Works for**: looks, room effects, masks, games, and Wall apps.
- **Calibrated room geometry**: your file reads the same cleaned scan fields as built-in Room
  FX: `edges.distance`, `edges.outward_normal` (pointing onto open wall), `edges.projectable`
  (0 to 1 wall mask excluding unreached gaps and clutter), `edges.anchors` (0 to 1 shelves, ledges,
  and corners), `depth.relief`, and `depth.occluders` (0 to 1 obstacle silhouette).
- **Safety cannot be bypassed**: flash rate, large-area white cap, eye patches, and the 8 ms
  frame-time guard run outside your file ([Keeping made things safe](safety.md)).
- **Next step**: choose **Open at the next step** to connect an external program at
  [step 7](07-program.md).
