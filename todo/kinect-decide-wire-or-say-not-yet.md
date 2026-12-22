---
id: kinect-decide-wire-or-say-not-yet
title: Kinect: either a person can turn it on, or nothing says it works
status: open
priority: 2
area: camera
files: [crates/lumap-session/src/vision.rs, crates/lumap-sources/src/live_input/os.rs, tools/lumap-kinect-bridge/README.md, crates/lumap-core/src/bedside_dock.rs]
depends: []
added: 2026-12-22
---
Audit 2026-12-22 (Kinect and depth flows, 26 findings). No Kinect flow can be reached: nothing in production starts DepthBridgeReceiver or KinectBridgeSupervisor (vision.rs 293 is a slot only a test fills, live_camera_osc.rs 745; os.rs 453 enabled: false). tools/lumap-kinect-bridge (C#) is a stub: both backends send empty masks and a ping in a loop and never read the sensor (KinectV2Backend.cs 54-61), CI does not build it, the installer does not ship it, and its README reads as working. Decide with the owner: build it for real (then the four to-dos kinect-* below come first) or take it out. Until then, done is: the bridge README says it is a stub, bedside_dock.rs 26 stops recommending 'Kinect v2 depth tracking', the headings in docs/rig/camera.md 260 and several-cameras.md 164 say 'planned' in the heading, tryout/dark-room-presence-and-kinect-bridge.md no longer names to-dos that do not exist, and plugging in a Kinect says in the camera list that lumap uses its colour picture only (camera.rs 178).

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.
