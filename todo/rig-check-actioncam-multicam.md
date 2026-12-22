---
id: rig-check-actioncam-multicam
title: Try action cameras and several cameras on the real rig
status: open
priority: 3
area: camera
files: [docs/rig/several-cameras.md, crates/lumap-session/src/scan/extra_cams.rs, crates/lumap-app/src/editor/panels/steps/camera_wifi.rs, crates/lumap-app/src/editor/panels/scan/place_by_light.rs, crates/lumap-app/src/editor/panels/scan/walkaround_ui.rs]
depends: []
added: 2026-12-14
---
The multi-camera and action camera work (overhaul-p4-actioncam-multicam-sync) is tested only with fakes, a loopback mock action camera and literal netsh text. On the rig, try each and fix what fails: (1) One phone webcam only, as today: Quick Scan, careful scan and drift check behave exactly as before (no new waits, no 'Participating cameras' row). (2) A Wi-Fi action camera (192.168.100.1) added with '+ Add camera' > 'Action camera (Wi-Fi)': its picture appears under 'Look through <id>', Rotate/Mirror turn it, and it opens through the composite backend (RTSP plus keep-alive) without a second stream. (3) Two cameras in one scan (phone webcam main plus a USB webcam or action camera): Pre-Flight shows the extra as ready; the scan sheet shows each camera's measured lag in ms; both lags look right (phone several hundred ms); the extra's view lands (Map 'Seen from' lists it); unplug the extra half way and the scan finishes and says '<name> was left out of the scan: ...'. (4) Action camera Wi-Fi on Windows: 'Look for action cameras' lists real adapters and ActionCam_/Sightline_ networks; with one adapter no join is offered and a second adapter is recommended; with a USB adapter, 'Join <ssid>' joins on it and the phone remote and webcam stay connected; joining is disabled while a projector window is open. (5) Place by light: the projector really lights the main camera's blind spots in the signal colour, the card's percentage rises as the second camera is pointed at them, and 'Done placing' gives a real 'Sees N% the wall camera cannot' line. (6) Walkaround: photos from three spots, a second photo without moving is refused, 'Scan from this spot' gives a moved spot its map, the fused lines appear, and after saving and reopening the show the spots come back.

Note (2026-12-14, todos-batch-10): Batch 10 added multi-camera takes, the projector sync flash and the SD card pull. None has met a real camera: the card list command byte (CARD_CMD_LIST = 0x01) is a guess proven only against a fake server, a 0.5 s flash may not be seen by an action camera, and the card pull holds the whole clip in memory. The ambient follow check (white then black every 3 minutes) is also untried on the rig.

Note (2026-12-15, actioncam-real-protocol): First try on the real camera (ActionCam_ba9876543210, one built-in adapter joined in Windows): the picture never started. lumap asked for rtsp://192.168.100.1:8080/MJPG and got 404; the control requests carried a length the camera does not expect, RestartStreaming was never sent, SETUP asked for UDP, and the reassembler rebuilt a JPEG header in front of pictures that carry their own. The backend was rewritten to what Sightline measured on this camera (fix/actioncam-real-protocol). Still to try on the camera after the rewrite: the picture under 'Look through', that it survives the hub restarting it and the Rig panel closing, the lag a scan measures, and what happens when Windows leaves the camera's Wi-Fi. Three connections that each got a 404 were all answered, so a connection that never plays does not use up the camera's one stream. With one adapter the computer has no internet while on the camera, and Windows went back to the home network by itself within minutes.

Note (2026-12-15, angry-hermann): 2026-12-15: the action camera works on the rig. 'Look through' gave DESCRIBE, SETUP and PLAY 200 and the first picture, 640x360, about 0.2 s after the control channel opened. The laptop's one Wi-Fi adapter was on the camera and the internet came over the phone's USB tether; Windows prefers the camera's gateway until the tether has a lower interface metric. The camera's Wi-Fi dropped on its own after about ten minutes with no stream open. Not tried yet: a scan through it, two cameras at once, and losing the Wi-Fi while the picture runs.

Note (2026-12-15, camera): Still needs the real action camera; none of this was tried on it. (a) Card: record a take, pull the clip from the Recording card: the list, the copy and the AVI ending follow what Sightline measured, but lumap's side met only a fake. See that the live picture ends and the camera's card says needs restarting. (b) Exposure: choose a lower one while the picture runs. Does the camera ack MenuSetParameter (0x0401, setting 1), does it read back, and does the live picture change at all, or only the filmed clip? Sightline never tried changing a setting (its row C9). If the live picture does not change, say so on the card or take the control away. (c) The grey checkered band along the foot of the picture (about 24 of 360 rows): the log line 'action camera: first picture' now says the JPEG's length, whether it has its own end marker, and how many blocks its data holds of those needed. CUT SHORT means the camera sent too little; a full scan means the band is in what the camera filmed or is lumap's own drawing. (d) The picture ending by itself after some minutes: the log line after the end says how long it ran, what it carried, whether the control channel was open and the last status bytes. Compare two or three endings (battery, distance, Windows changing network). (e) Two action cameras on two adapters, each slot with its adapter's address.

## Docs & ADRs to update

- User documentation pages:
  - `docs/rig/several-cameras.md` -- multi-camera chooser wording and camera role notes.
  - `docs/rig/action-camera.md` -- wireless / Wi-Fi camera setup, gateway probing, password join, and Generalplus scope.
  - `docs/rig/scan.md` -- room scan workflow, aiming, and user recovery prompts.
  - `docs/reference/troubleshooting.md` -- add symptoms, diagnostic hints, and recovery steps for new failure/fallback states.
- UI copy, glossary & docs validation:
  - `docs/terms.json` & `docs/ordinary-names.txt` -- register any new user-facing labels, buttons, or glossary concepts.
  - Rebuild `site/` (`cargo xtask docs`) and run `cargo xtask check-docs` + `cargo xtask check-site-docs` before finishing.
- Architecture Decision Record (ADR / Plans): docs/adr/NNNN-rig-check-actioncam-multicam.md -- record protocol/probe selection, adapter binding for shared camera AP subnets, and redaction of Wi-Fi/RTSP credentials.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` (under 0.16.1) -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: audit C24: its note speaks of an ambient follow check that flashes white then black every 3 minutes; projector-moved-seen-without-white says the white check is off until asked for. That to-do owns the rule.
