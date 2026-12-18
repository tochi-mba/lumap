---
id: kinect-dark-room-bridge
title: Optional Windows Kinect v1 and v2 sidecar streams dark-room depth, bodies and wall taps into lumap
status: open
priority: 3
area: camera
files: [crates/lumap-sources/src/live_input/os.rs, docs/rig/camera.md, docs/rig/several-cameras.md]
depends: [external-depth-and-body-input]
added: 2026-12-17
---
Used Xbox 360 Kinect v1 (Microsoft 1414) and Xbox One Kinect v2 sensors cost very little secondhand and provide active IR/depth plus person-index masks and skeletons that work in total darkness. Binding Kinect SDK DLLs in Rust would add unsafe FFI and break macOS/Linux builds; keeping it as an optional external Windows sidecar keeps Tier-1 webcams zero-friction while unlocking Tier-2 dark-room depth for users with either sensor.

The plan: One optional `lumap-kinect-bridge` Windows sidecar outside the Cargo workspace supporting both Kinect v1 and Kinect v2 over the common `external-depth-and-body-input` protocol.

**What:**
1. Ship source/blueprint for a small standalone Windows sidecar (`tools/lumap-kinect-bridge/`, outside Cargo so Rust stays `#![forbid(unsafe_code)]` and macOS/Linux builds stay clean) with two runtime-detected sensor backends:
   - **Kinect v1 (Xbox 360 / Microsoft 1414):** Kinect for Windows SDK v1.8, 640x480 depth + player-index segmentation mask, IR stream, 2 full skeletons (plus up to 6 tracked player positions), works over standard USB 2.0 + external 12V sensor power adapter.
   - **Kinect v2 (Xbox One / Windows v2):** Kinect for Windows SDK v2.0, 512x424 active ToF depth + IR + `BodyIndexFrame`, 6 full skeletons + `FaceFrame`, requires dedicated USB 3.0 controller + Xbox One PC USB 3.0 Adapter (or 12V mod).
2. Auto-detect whichever Kinect runtime and connected sensor (v1 or v2) is present, normalizing depth/player masks, skeletons, head pose, and 3D wall-plane proximity taps (1-3 cm band -> `/lumap/bridge/touch/<id>`) into the shared `external-depth-and-body-input` feed.
3. When present beside `lumap.exe` and enabled by the user, `lumap-sources/src/live_input/os.rs` spawns it via `background`, passing lumap's PID so the sidecar self-terminates immediately if lumap exits or crashes (never leaving the USB camera/depth device locked).
4. Document hardware differences cleanly in `docs/rig/camera.md` and `docs/rig/several-cameras.md`: standard webcams remain first-class default; Kinect v1 vs v2 trade-offs (USB 2.0 vs USB 3.0, FOV, skeleton count, IR depth clarity, adapter needs).

**Files:** `lumap-sources/src/live_input/os.rs`, new `tools/lumap-kinect-bridge/` blueprint, `docs/rig/{camera.md,several-cameras.md}`.

**Needs:** `external-depth-and-body-input`.

**Done when:** Wire-protocol serialization tests covering both v1 (`640x480`) and v2 (`512x424`) depth/mask frames, mock-bridge supervisor lifecycle tests (clean shutdown & fallback when bridge binary or runtime is absent), and documentation checks (`xtask check-docs`, `xtask check-platforms-isolation`) pass on CI without requiring physical Kinect hardware.
