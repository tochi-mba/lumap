---
id: camera-gap-is-not-a-still-room-at-night
title: A camera gap does not put the room to sleep or drop it to dark
status: open
priority: 2
area: ambient
files: [crates/lumap-session/src/state/ambient_night.rs, crates/lumap-session/src/state/ambient_presence.rs, crates/lumap-app/src/editor/panels/steps/ambient/presence.rs]
depends: []
added: 2026-12-21
---
Left from camera-dropout-is-not-an-arrival (2026-12-21). Four things a gap in the camera's pictures still does: (1) night-mode auto-sleep reads presence.seeing_someone, false during a gap, so its stillness timer keeps counting and a long dropout can put the room to sleep (ambient_night.rs about 337): hold the timer through a gap as presence does. (2) The Presence card says 'Presence: Manual only' and that there is no camera picture during a short gap: say the camera is being waited for. (3) When the camera comes back after more than 30 s into an empty dark room the scene drops from lit to dark with no fade. (4) Zone-only set-ups (presence off) can react to the first zone frame after a reconnect: give zones the same settle time. ambient_presence.rs is at 999 lines: move its extra_tests module out first.

Review 2026-12-22 (detail and UI/UX added; nothing above was changed):

Where it lives (checked by grep): the stillness sleep is in
`crates/lumap-session/src/state/ambient_night.rs`; presence is
`crates/lumap-session/src/state/ambient_presence.rs` (735 lines on 2026-12-22, not 999: the
note about moving `extra_tests` out first no longer holds); the card's words are in
`crates/lumap-app/src/editor/panels/steps/ambient/presence.rs` ("Presence: Manual only" at
about line 86, reading `presence.seeing_someone`).

Done looks like, one test for each of the four, with the fake camera through the session's
frame step:
1. A person is in the room, the camera stops for 20 minutes, night mode is on: the room
   does not go to sleep; when the camera is back the stillness timer goes on from where it
   was.
2. During a 10 s gap the card reads the waiting words below (a UI test in
   `ui_tests/ambient_tests.rs` or `night_tests.rs`).
3. Camera back after 40 s into an empty dark room: the scene goes from lit to dark over
   the normal fade, measured in frames, never in one frame.
4. Zones only, presence off: the first zone frame after a reconnect triggers nothing
   until the settle time has passed.

UI/UX:
- Words on the Presence card during a gap: "Waiting for the camera to come back. The room
  stays as it is." After a minute, add the next step: "Still no picture. Check the
  camera's cable or Wi-Fi." with a button to the **Camera** card in Rig.
- "Presence: Manual only" stays for the case where there is truly no camera.
- Nothing is said on the wall. A gap must never look like a person arriving or leaving: no
  wake, no sleep, no flash.
- For an expert: the hover on the pill gives how long the gap has lasted.
- In a show: unchanged; ambient rules do not act while live.
- Docs: `docs/ambient/presence.md`, the paragraph on gaps; CHANGELOG under Fixed.

Size: one change (four small faults in two files).

## Docs & ADRs to update

docs/ambient/presence.md, the paragraph on gaps.
