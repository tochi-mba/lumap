---
id: camera-unplug-replug-reenumeration-and-ae-settle
title: Handle camera unplug/replug re-enumeration, USB reorder, and AE settle cleanly
status: open
priority: 1
area: camera
files: [crates/lumap-sources/src/camera_hub/mod.rs, crates/lumap-sources/src/camera_hub/health.rs, crates/lumap-sources/src/live_input/kinect_camera.rs, crates/lumap-sources/src/live_input/camera/reopen.rs, crates/lumap-sources/src/live_input/camera/remembered.rs, crates/lumap-session/src/eyes/trust.rs, crates/lumap-app/src/editor/moved.rs]
depends: []
added: 2026-12-30
---

**What:** Make camera unplug/replug cycles match returning sensors by stable identity (`remembered.rs` / USB path when available), reset stale `NudgeTracker` pose state on reconnect, and apply an auto-exposure/auto-focus settle window before trusting brightness or running move checks so replugged webcams and Kinects recover smoothly without restart storms.
**Why the user would notice:** Replugging a webcam or Kinect into a different USB port can reorder device indices, emit a few pitch-black or overexposed warmup frames while auto-exposure settles, and previously triggered silent-stream `WENT_QUIET` restart storms or false `MovedFar` / `TooDimToConfirm` lockouts right after reconnect.
**How:**
- Track reconnect transitions in `camera_hub/mod.rs` and `camera_hub/health.rs` (coordinated with `live_input/camera/reopen.rs` and `live_input/kinect_camera.rs`).
- On disconnect/reconnect, invoke `NudgeTracker::reset_camera` (`eyes/trust.rs`) and start an AE/AF settle timer (ignoring initial warmup frames for luminance deltas and move alerts until frame brightness stabilizes).
- Back off reopening missing devices in `camera_hub` instead of spinning `WENT_QUIET` restarts every 3 seconds; clear stale frames immediately when a device vanishes.
- Cross-check resolution/aspect match against the saved scan (`PoseState::SizeMismatch`) after USB re-enumeration in case the driver came back at a different default mode.
**Done when:** Unit tests verify unplug/replug resets pose guard state, ignores initial black/blown-out AE warmup frames without false move warnings, backs off missing devices without restart storms, and catches resolution changes on reconnect.
**Size:** medium. **Value:** 5. **Sure:** 4.

## Docs & ADRs to update

- `docs/rig/camera.md` -- document unplug/replug recovery and warmup settle window.
