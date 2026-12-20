---
id: input-helper-off-the-frame
title: The input helper is never waited for on the frame thread
status: open
priority: 1
area: sources
files: [crates/lumap-sources/src/live_input/input_inject.rs]
depends: []
added: 2026-12-20
---
Review 2026-12-20 (updater, installer, subprocesses). The PowerShell input helper is polled on the frame thread every 0.25 s with no timeout (session state/control_batch7.rs 367-385; input_inject.rs 525-585): any show with a Screen source stalls on each spawn and for ever if the helper hangs. Give it its own thread with try_send, as the gamepad helper has. Same class, one click each: Re-test stream runs netsh on the frame thread (app panels/steps/camera_slots_wifi.rs 120); stopping a camera kills and waits for ffmpeg on the frame thread (camera_hub/mod.rs 381, camera/ffmpeg.rs 447-460); a say of 49 KB blocks on the speech helper's pipe (web/routes.rs 652, voice.rs 368-387): cap at 2000 characters.

## Docs & ADRs to update

- CHANGELOG.md if a person would notice; the page that describes it.
