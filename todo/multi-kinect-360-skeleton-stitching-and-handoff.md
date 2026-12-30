---
id: multi-kinect-360-skeleton-stitching-and-handoff
title: Stitch overlapping 3D skeletons across multiple Kinects with persistent player handoff
status: open
priority: 2
area: vision
files: [crates/lumap-vision/src/depth_input.rs, crates/lumap-app/src/editor/live_camera_osc.rs, crates/lumap-app/src/editor/watching.rs]
depends: [multi-kinect-projector-space-3d-point-cloud-fusion]
added: 2026-12-30
---

**What:** Transform body joints from multiple registered Kinects into the shared 3D room coordinate frame, fuse overlapping detections into one clean confidence-weighted skeleton per person, and hand off player IDs/colours smoothly as someone walks between sensors or turns 360 degrees.
**Why the user would notice:** Multi-wall rooms and games stop flickering, losing limbs when a player turns sideways, or spawning duplicate players in the overlap zone between two Kinects.
**How:**
- Cluster torso/pelvis/head centroids across sensors in 3D room space (Hungarian/nearest-neighbour match with hysteresis) to identify when two sensors see the same person.
- Per joint, blend or select the highest-confidence observation (preferring unoccluded `Tracked` joints over `Inferred`) and emit unified `/lumap/stage/body/<id>/joint/<idx>` and `/lumap/stage/viewer/0` OSC streams.
- Keep player IDs ephemeral in memory only: never persist identity data to project files or settings, matching lumap's privacy rule.
**UI/UX:** No extra configuration required once sensors are aligned; Game Mode receives one clean set of bodies regardless of how many Kinects watch the room.
**Done when:** Tests with two synthetic overlapping sensors tracking one walking/turning person produce exactly one stitched skeleton stream with no ID swap across sensor handoff and zero persisted person data.
**Size:** large. **Value:** 5. **Sure:** 4.

## Docs & ADRs to update

- User documentation pages:
  - `docs/interactive/hands.md` -- multi-sensor body tracking and privacy note.
  - `docs/rig/several-cameras.md` -- overlapping coverage and player handoff.
- UI copy, glossary & docs validation:
  - `docs/terms.json` & `docs/ordinary-names.txt`.
  - Run `cargo xtask docs`, `cargo xtask check-docs`, and `cargo xtask check-site-docs`.
- Release notes & verification:
  - `CHANGELOG.md` and `tryout/` card for walking between two sensors.
