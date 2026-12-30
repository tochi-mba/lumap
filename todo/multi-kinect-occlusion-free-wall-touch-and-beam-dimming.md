---
id: multi-kinect-occlusion-free-wall-touch-and-beam-dimming
title: Fuse opposite-corner Kinects for occlusion-free wall touch and fail-safe union beam dimming
status: open
priority: 2
area: vision
files: [crates/lumap-vision/src/depth_input.rs, crates/lumap-session/src/beam.rs, crates/lumap-session/src/beam_judge.rs, crates/lumap-app/src/editor/watching.rs]
depends: [multi-kinect-projector-space-3d-point-cloud-fusion]
added: 2026-12-30
---

**What:** Combine registered depth sensors in room space so opposite-corner sensors provide grazing-angle wall-touch accuracy and fail-safe union beam dimming whenever one sensor's line of sight is blocked by a person or prop.
**Why the user would notice:** With one sensor, a person standing in front of their own hand hides touches and shadows from the sensor. With two sensors placed across the room, touches keep registering reliably and projector beams dim anywhere either sensor detects a person in the beam.
**How:**
- Deduplicate and merge wall-touch contacts across sensors in shared wall-plane `(u, v)` coordinates with confidence weighted by each sensor's viewing angle and distance to the wall.
- For beam dimming, project every active sensor's foreground person silhouette into projector raster space and combine with fail-safe union semantics (consistent with owner decision D1: unsure or occluded counts as occupied, never brightens early).
- Degrade gracefully to the remaining healthy sensor(s) if one Kinect disconnects mid-show, logging a calm notice on the editor screen without interrupting playback.
**UI/UX:** Show which sensors currently contribute to touch and beam dimming on the Camera card; keep blackout and D1 dim-on-loss behavior unchanged.
**Done when:** Tests prove a hand occluded from sensor A still fires `/lumap/stage/touch/<id>` from sensor B, and a person visible only to sensor B keeps the projector beam dimmed even when sensor A reports clear.
**Size:** medium. **Value:** 5. **Sure:** 4.

## Docs & ADRs to update

- User documentation pages:
  - `docs/rig/several-cameras.md` -- dual-Kinect occlusion-free touch and beam dimming.
  - `docs/rig/camera.md` -- touch and beam dimming sensor status.
- UI copy, glossary & docs validation:
  - `docs/terms.json` & `docs/ordinary-names.txt`.
  - Run `cargo xtask docs`, `cargo xtask check-docs`, and `cargo xtask check-site-docs`.
- Release notes & verification:
  - `CHANGELOG.md` and `tryout/` card for occluded hand touch and beam dimming.
