---
id: multi-kinect-true-3d-room-mesh-and-auto-planes
title: Fuse multi-view metric depth and accelerometer gravity into 3D room meshes and auto-planes
status: open
priority: 2
area: session
files: [crates/lumap-vision/src/depth_input.rs, crates/lumap-vision/src/room_fx/mod.rs, crates/lumap-session/src/scan/mod.rs, tools/lumap-kinect-bridge/KinectV1Backend.cs]
depends: [multi-kinect-projector-space-3d-point-cloud-fusion]
added: 2026-12-30
---

**What:** Combine registered multi-Kinect metric depth frames (`mm`) and the Kinect v1 accelerometer gravity vector with optical projector scans to generate true 3D room meshes, mathematically level vertical/horizontal planes regardless of projector tilt, and pixel-accurate furniture occluder cutouts for Room FX (such as Peekaboo).
**Why the user would notice:** Today optical scans infer surfaces from 2D projector-camera correspondence alone. Metric 3D depth fused from multiple angles fills hidden corners, guarantees straight vertical walls and level shelves even with a slanted projector, and gives Room FX crisp real-world occluder edges so effects emerge naturally from behind furniture.
**How:**
- Expose Kinect v1 `AccelerometerGetCurrentReading()` gravity vector from `KinectV1Backend.cs` as an optional metadata OSC packet (`/lumap/bridge/gravity`).
- Fuse multi-sensor registered depth frames into a coarse metric TSDF / voxel occupancy grid and run RANSAC plane fitting constrained to gravity vertical/horizontal normals.
- Derive furniture depth-step occluder masks for Room FX anchoring and compare against optical scan edges so glass/reflective dropouts fall back cleanly to optical data.
**UI/UX:** Automatically improves surface detection and Room FX occluders when aligned Kinect depth is present during a scan, with a clear "Enhanced with 3D depth" summary on the scan done sheet.
**Done when:** Tests on synthetic slanted-projector + shelf scenes with two depth viewpoints recover vertical wall planes within `< 1 deg` of true gravity vertical and generate accurate occluder masks behind the shelf edge.
**Size:** large. **Value:** 5. **Sure:** 4.

## Docs & ADRs to update

- User documentation pages:
  - `docs/rig/camera.md` -- metric depth enhancement during room scanning.
  - `docs/rig/several-cameras.md` -- multi-view 3D depth fusion.
- UI copy, glossary & docs validation:
  - `docs/terms.json` & `docs/ordinary-names.txt`.
  - Run `cargo xtask docs`, `cargo xtask check-docs`, and `cargo xtask check-site-docs`.
- Release notes & verification:
  - `CHANGELOG.md` and `tryout/` card comparing optical-only vs depth-enhanced scan planes and Room FX occluders.
