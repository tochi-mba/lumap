---
id: position-check-stops-flashing-the-room
title: The three-minute position check stops flashing the wall white, at night and through a blackout
status: open
priority: 1
area: ambient
files: [crates/lumap-session/src/follow.rs, crates/lumap-app/src/editor/follow_run.rs, crates/lumap-app/src/editor/lab/placed.rs, crates/lumap-app/src/editor/lab/photo.rs, crates/lumap-app/src/editor/outputs.rs, crates/lumap-app/src/editor/live_gamepad.rs, crates/lumap-app/src/editor/live.rs, crates/lumap-session/src/state/ambient_presence.rs, crates/lumap-core/src/presence.rs, crates/lumap-session/src/state/ambient.rs]
depends: []
added: 2026-12-15
---
Checked a second time in the code by the session that keeps this list. Do the small fix here: no
white check while blacked out, while the room rests or is dark, or at night; a switch for it; a
busy camera pauses presence and never resets it; and the old show is never shown on the way back.
The better check is todo/projector-moved-seen-without-white.md.

What is wrong: **A full white wall every three minutes, through a blackout, in the dark, all
night. Seen in code.**
- What the user meets: with a scanned projector, its window open, an ambient scene and a camera
  chosen, the wall goes full white, then black, about every three minutes, for at least a couple
  of seconds each time. It also wakes the phone's camera each time, though presence was never
  turned on. There is no setting to stop it.
- Evidence: `WATCH_EVERY` is 3 min (`session/follow.rs:18`). `tick_follow`, `ambient_on_wall` and
  `wall_free_for_follow` (`app/editor/follow_run.rs:20-79`) look at running shows, scans and the
  camera, and never at blackout, presence, the hour or a setting. `app/editor/lab/placed.rs` puts
  up 255 then 0. Each picture waits 1.2 s to settle, up to 10 s for a slow camera, and up to 25 s
  in all (`app/editor/lab/photo.rs:20-28`). `app/editor/outputs.rs:325-336` draws the scan picture
  with no blackout test, while the reveal, toast, cursor and countdown beside it all have one
  (:339, :429, :434).
- Fix now: refuse while blacked out, while presence is Resting or Dark, and in the Night part, and
  give it a switch. Better: `projector-moved-seen-without-white`.

What is wrong: **That check also breaks presence. Seen in code.**
- What the user meets: in a scanned room *Dark* never comes, "Room empty for N minutes" never
  fires for N above about 3, and a manual override never ends by itself, all of which the docs
  promise.
- Evidence: the white picture makes `optical_scan_active` true (`app/editor/live_gamepad.rs:20`),
  so `watch_vision` drops its worker and returns nothing (`app/editor/live.rs:706`).
  `feed_presence(None)` ticks presence switched off and zeroes the empty minutes
  (`state/ambient_presence.rs:128-155`); `PresenceFlow::tick` then forgets the last movement and
  goes back to full (`core/presence.rs:224`). The defaults are rest after 180 s, dark after 900 s,
  override ends after 600 s. The reset comes about every 185 to 230 s.
- Fix: a camera that is busy must *pause* presence (keep the quiet time), not reset it. Only a
  camera that is gone resets it.

What is wrong: **Each check also throws the scene away and shows the old show. Seen in code.**
- `wall_is_needed` (`state/ambient.rs:166`) sets the mix to 0 at once (`core/ambient.rs:240`).
  Afterwards it climbs back over 3 s, and while it does the show's own surfaces are drawn at `1 -
  mix` (`ambient_ops.rs:143`): white, black, the last show at full, then ambient. "Ambient
  changes" rules fire off and on, `/ambient/active` toggles and the sounds cut, every three
  minutes.

Paths: `core`, `session`, `app`, `sources`, `vision` stand for crates/lumap-core/src and so on;
`state/` is crates/lumap-session/src/state/. Read from the code on 2026-12-15, not run: line
numbers may have moved.

A second audit found another place that starts the same white flash. Stop both in one change.

What is wrong: **lumap flashes the wall white without being asked.** Seen in the code:
`placed_check.rs:37-60` starts its white-then-black check by itself when a scanned show is open
and a projector window is on. The same flash every three minutes in ambient is already
`position-check-stops-flashing-the-room`; this second starter, when a show is opened, is not in
that task and should be added to it.

Read from the code on 2026-12-15, before the camera worker's changes were merged, and not run on
the rig: line numbers may have moved. The sums for the patchwork come from a made-up model, not
from real pictures.
