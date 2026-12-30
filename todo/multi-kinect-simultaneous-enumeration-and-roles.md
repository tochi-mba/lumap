---
id: multi-kinect-simultaneous-enumeration-and-roles
title: Enumerate and run multiple Kinects simultaneously by UniqueKinectId with per-sensor roles
status: open
priority: 2
area: sources
files: [tools/lumap-kinect-bridge/Program.cs, tools/lumap-kinect-bridge/KinectV1Backend.cs, tools/lumap-kinect-bridge/KinectV2Backend.cs, crates/lumap-sources/src/live_input/kinect.rs, crates/lumap-sources/src/live_input/kinect_probe.rs, crates/lumap-sources/src/live_input/kinect_camera.rs, crates/lumap-session/src/kinect_settings.rs]
depends: []
added: 2026-12-30
---

**What:** Allow `lumap-kinect-bridge` and `lumap` to open more than one Kinect at once (multiple Kinect v1 sensors on separate USB host controllers, or Kinect v1 paired with Kinect v2), addressing each sensor by its stable hardware `UniqueKinectId` instead of taking only the first `Connected` device, and assigning each sensor an explicit role (`WallTouch`, `Audience`, `Desk`, `SideBeamWatch`).
**Why the user would notice:** Today `lumap-kinect-bridge` exits with code 3 when two Kinects are ready and forces the user to pick only one. Users with a spare Xbox 360 Kinect or a v1 + v2 pair can put one on each wall or corner without manual switching.
**How:**
- Add `--device-id <UniqueKinectId>` and `--list-devices` JSON/text enumeration to `lumap-kinect-bridge`, plus per-sensor USB root-hub / host-controller inspection so `lumap` warns when two Kinect v1 sensors share one USB 2.0 root hub (480 Mbps isochronous bandwidth limit).
- Run one supervised `KinectBridgeController` per configured sensor (each with ephemeral loopback TCP/UDP ports) and extend `kinect_camera.rs` + `KinectSettings` to key frames, tilt, wall distance, and roles by sensor ID.
- Surface per-sensor role dropdowns and `InsufficientBandwidth` diagnostics in plain English.
**UI/UX:** Keep the default single-Kinect experience zero-setup. Only show the multi-sensor role list when two or more sensors are connected.
**Done when:** Unit tests cover enumerating multiple sensors by `UniqueKinectId`, assigning independent roles/ports, and reporting shared USB root-hub bandwidth warnings cleanly; C# bridge compiles with `/warn:4` (0 warnings) and passes `--self-test`.
**Size:** large. **Value:** 5. **Sure:** 4.

## Docs & ADRs to update

- User documentation pages:
  - `docs/rig/camera.md` -- multi-Kinect sensor selection and roles.
  - `docs/rig/several-cameras.md` -- using multiple depth sensors alongside RGB cameras.
- UI copy, glossary & docs validation:
  - `docs/terms.json` & `docs/ordinary-names.txt` -- register any new labels.
  - Run `cargo xtask docs`, `cargo xtask check-docs`, and `cargo xtask check-site-docs`.
- Architecture Decision Record (ADR): Consider `docs/adr/NNNN-multi-kinect-roles.md` for persisted per-sensor settings schema.
- Release notes & verification:
  - `CHANGELOG.md` and `tryout/` card for testing two physical Kinects on separate USB controllers.
