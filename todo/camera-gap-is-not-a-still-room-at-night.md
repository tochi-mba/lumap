---
id: camera-gap-is-not-a-still-room-at-night
title: A camera gap does not put the room to sleep or drop it to dark
status: open
priority: 2
area: ambient
files: [crates/lumap-session/src/state/ambient_night.rs]
depends: []
added: 2026-12-21
---
Left from camera-dropout-is-not-an-arrival (2026-12-21). Four things a gap in the camera's pictures still does: (1) night-mode auto-sleep reads presence.seeing_someone, false during a gap, so its stillness timer keeps counting and a long dropout can put the room to sleep (ambient_night.rs about 337): hold the timer through a gap as presence does. (2) The Presence card says 'Presence: Manual only' and that there is no camera picture during a short gap: say the camera is being waited for. (3) When the camera comes back after more than 30 s into an empty dark room the scene drops from lit to dark with no fade. (4) Zone-only set-ups (presence off) can react to the first zone frame after a reconnect: give zones the same settle time. ambient_presence.rs is at 999 lines: move its extra_tests module out first.

## Docs & ADRs to update

docs/ambient/presence.md, the paragraph on gaps.
