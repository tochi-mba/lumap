---
id: kinect-full-vision-hands-zones-shadows-and-room-fx
title: Feed Kinect depth foreground, hands, zones, shadows, and room FX across live vision
status: open
priority: 1
area: sources
files: [tools/lumap-kinect-bridge/DepthForeground.cs, tools/lumap-kinect-bridge/KinectV1Backend.cs, tools/lumap-kinect-bridge/KinectV2Backend.cs, crates/lumap-vision/src/depth_input.rs, crates/lumap-vision/src/depth_input_fusion.rs, crates/lumap-vision/src/what_is_it.rs, crates/lumap-session/src/vision.rs, crates/lumap-session/src/vision_depth.rs, crates/lumap-session/src/vision_catch.rs, crates/lumap-session/src/state/companion_runtime.rs, crates/lumap-app/src/editor/beams.rs, crates/lumap-app/src/editor/live_hands.rs, crates/lumap-app/src/editor/live_camera_osc.rs]
depends: []
added: 2026-12-30
---

**What:** Route full Kinect depth data into every live vision consumer: depth-based foreground masks in `lumap-kinect-bridge` (`DepthForeground.cs`), fused depth-plus-webcam input (`depth_input_fusion.rs`) with hands, zones, shadows, presence, and catch reactions, plus live beam dimming, hand driving, companion runtime state, and OSC outputs.
**Why the user would notice:** Kinect users get reliable silhouettes, hands, zones, shadow tracking, and room FX reactions even in low light or projected glare where a plain RGB webcam loses track, without empty or stale depth frames erasing what the webcam still sees.
**How:**
- Extract normalized depth foreground masks in `DepthForeground.cs` for both `KinectV1Backend.cs` and `KinectV2Backend.cs` so silhouettes work even when skeletal tracking drops out.
- Extend `depth_input.rs` and add `depth_input_fusion.rs` to fuse depth silhouettes, skeletons, hands, and wall-touch points with RGB webcam signals and `what_is_it.rs` readings safely.
- Wire fused depth signals through `vision.rs`, `vision_depth.rs`, `vision_catch.rs`, and `companion_runtime.rs`, and forward them to `beams.rs`, `live_hands.rs`, and `live_camera_osc.rs`.
**Done when:** Unit tests cover depth foreground fusion, fallback behavior on empty or stale frames, hand/zone/shadow propagation, and OSC forwarding; `lumap-kinect-bridge` builds cleanly with zero warnings and passes `--self-test`.
**Size:** large. **Value:** 5. **Sure:** 5.

## Docs & ADRs to update

- User documentation pages:
  - `docs/rig/camera.md` -- Kinect foreground, hand, zone, and shadow tracking behavior.
  - `docs/vision.md` -- depth-fused live vision signals and fallback rules.
  - `docs/presence.md` -- combining depth and webcam presence.
  - `docs/rig/beam-dimming.md` -- depth silhouette masking for beam dimming.
- UI copy, glossary & docs validation:
  - `docs/terms.json` & `docs/ordinary-names.txt` -- register any new labels.
  - Run `cargo xtask docs`, `cargo xtask check-docs`, and `cargo xtask check-site-docs`.
- Architecture Decision Record (ADR): Update or link from `docs/adr/0010-depth-for-every-reading.md` and `docs/adr/0026-room-keep-your-shadow.md` if behavior expanded.
- Release notes & verification:
  - `CHANGELOG.md` and `tryout/` card for live Kinect hands, zones, shadows, and room FX.
