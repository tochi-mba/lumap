---
id: overhaul-p4-actioncam-multicam-sync
title: Wire ActionCam Wi-Fi backend, per-camera views, true synced Multi-Cam Scan, Place-by-Light & Walkaround
status: open
priority: 2
area: camera
files: [crates/lumap-sources/src/live_input/camera/mod.rs, crates/lumap-sources/src/live_input/camera/actioncam.rs, crates/lumap-sources/src/live_input/actioncam_wifi.rs, crates/lumap-app/src/editor/scan/multicam.rs, crates/lumap-app/src/editor/panels/scan/place_by_light.rs, crates/lumap-app/src/editor/panels/scan/walkaround_ui.rs, crates/lumap-app/src/editor/panels/steps/camera.rs]
depends: [overhaul-p4-calibration-studio-isolation]
added: 2026-12-12
---
Connect existing ActionCam, Wi-Fi discovery, and multi-camera scan/walkaround backends to runtime.

What & Why:
- `camera/mod.rs:119` hardcodes `FfmpegCamera`, leaving `ActionCamBackend` and `actioncam_wifi` with 0 callers.
- `scan/session.rs:533,677` passes hardcoded `0u64` lag, opens aux cameras lazily after Main starts, takes unsynced single frames, and ignores `Care::Auto` (`multicam.rs:140,150`).
- `CameraSetup` (`camera.rs:108`) splits `device`/`view` from `views: Vec<CameraSlot>` (aux cameras have no `CameraView` rotation or live preview tile).
- `place_by_light.rs:64` never sets `editor.scan_pattern` and compares Main against itself; `walkaround_ui.rs` clones main scans, fakes sine-wave 3D depth (`walkaround.rs:163`), and never saves to disk.

Changes:
1. Build a composite `CameraBackend` dispatching `CameraKind::Device` -> `FfmpegCamera` and `CameraKind::ActionCam` -> `ActionCamBackend`; wire `actioncam_wifi` (`list_adapters`, `list_actioncam_networks`, `advise_adapter`, `join_network`) into Camera Setup & Calibration Studio.
2. Unify `CameraSetup` so every camera slot owns a `CameraView`, live preview tile, and lag readout.
3. Pre-warm all aux slots during Pre-Flight, measure per-camera lag via `measure_lag_ms`, pace capture delays, collect multi-frame medians, and mirror `Care::Auto` into `MultiCamCapture`.
4. Wire `place_by_light.rs` to project `unreached_signal_pattern`, monitor live aux coverage, and evaluate real coarse scans; upgrade Walkaround into real multi-spot persisted captures (detecting camera move, saving spots, fusing views).

Done looks like:
- Integration tests with mock ActionCam TCP/RTSP/RTP stream, synced 2-camera capture lag pacing, live `place_by_light` signal pattern emission, and persisted Walkaround spot fusion.
