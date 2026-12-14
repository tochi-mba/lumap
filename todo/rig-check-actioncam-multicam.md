---
id: rig-check-actioncam-multicam
title: Try action cameras and several cameras on the real rig
status: open
priority: 3
area: camera
files: [docs/multi-camera.md, crates/lumap-session/src/scan/extra_cams.rs, crates/lumap-app/src/editor/panels/steps/camera_wifi.rs, crates/lumap-app/src/editor/panels/scan/place_by_light.rs, crates/lumap-app/src/editor/panels/scan/walkaround_ui.rs]
depends: []
added: 2026-12-14
---
The multi-camera and action camera work (overhaul-p4-actioncam-multicam-sync) is tested only with fakes, a loopback mock action camera and literal netsh text. On the rig, try each and fix what fails: (1) One phone webcam only, as today: Quick Scan, careful scan and drift check behave exactly as before (no new waits, no 'Participating cameras' row). (2) A Wi-Fi action camera (192.168.100.1) added with '+ Add camera' > 'Action camera (Wi-Fi)': its picture appears under 'Look through <id>', Rotate/Mirror turn it, and it opens through the composite backend (RTSP plus keep-alive) without a second stream. (3) Two cameras in one scan (phone webcam main plus a USB webcam or action camera): Pre-Flight shows the extra as ready; the scan sheet shows each camera's measured lag in ms; both lags look right (phone several hundred ms); the extra's view lands (Map 'Seen from' lists it); unplug the extra half way and the scan finishes and says '<name> was left out of the scan: ...'. (4) Action camera Wi-Fi on Windows: 'Look for action cameras' lists real adapters and ActionCam_/Sightline_ networks; with one adapter no join is offered and a second adapter is recommended; with a USB adapter, 'Join <ssid>' joins on it and the phone remote and webcam stay connected; joining is disabled while a projector window is open. (5) Place by light: the projector really lights the main camera's blind spots in the signal colour, the card's percentage rises as the second camera is pointed at them, and 'Done placing' gives a real 'Sees N% the wall camera cannot' line. (6) Walkaround: photos from three spots, a second photo without moving is refused, 'Scan from this spot' gives a moved spot its map, the fused lines appear, and after saving and reopening the show the spots come back.
