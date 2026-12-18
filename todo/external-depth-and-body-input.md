---
id: external-depth-and-body-input
title: Accept live depth masks, 3D bodies and wall touches from any external sensor bridge without SDK lock-in
status: open
priority: 3
area: vision
files: [crates/lumap-sources/src/live_input/mod.rs, crates/lumap-session/src/vision.rs, crates/lumap-app/src/editor/live_camera.rs]
depends: [vision-osc-multi-hand-touch-and-viewer]
added: 2026-12-17
---
Projectors shine brightest in dark rooms where standard RGB webcams go blind. Active IR/depth sensors (Kinect v2 sidecar, iPhone LiDAR/ARKit, RealSense, MediaPipe) solve dark-room body tracking, instant person occlusion, and true wall touch - without coupling lumap's `#![forbid(unsafe_code)]` cross-platform Rust workspace to proprietary C++/COM SDKs.

The plan: Sensor-agnostic local ingest boundary for masks, 3D joints, and touches, with seamless webcam fallback.

**What:** Define a small, documented local protocol so any external depth or skeleton sidecar can push:
1. A normalized 8-bit grayscale person/silhouette mask (and optional 16-bit depth map) into `lumap-sources/src/live_input` -> `crates/lumap-vision/src/depth_input.rs` (new pure module), via localhost UDP/TCP frame stream or named shared memory (all OS-specific transport details strictly isolated inside approved platform modules under `live_input/`).
2. 3D body joints, viewer head pose (`x, y, z, yaw, pitch`), and plane-calibrated wall touches over local Vision OSC (`/lumap/bridge/body/...`, `/lumap/bridge/touch/<id>`), normalized onto lumap's mapped wall coordinates.
3. Feed the incoming person mask directly into SafeMap person/clutter avoidance, beam dimming (protecting faces in pitch-black rooms), and follower/zone presence without needing visible light.
4. Watchdog timeout: if frames stop for 1.5 s (cable pulled, bridge closed), drop cleanly back to standard RGB webcam tracking with a calm status note and zero interruption to the live show.

**Files:** new pure `crates/lumap-vision/src/depth_input.rs`, `lumap-sources/src/live_input/mod.rs`, `lumap-session/src/vision.rs`, `lumap-app/src/editor/live_camera.rs`.

**Needs:** `what-the-camera-should-see`, `vision-osc-multi-hand-touch-and-viewer`.

**Done when:** Tests with a mock local sender verify mask decoding into SafeMap/beam-dimming, 3D joint and touch forwarding to Vision OSC, invalid/oversized packet rejection, and clean fallback to RGB webcam mode after 1.5 s timeout.
