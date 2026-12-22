---
id: slow-camera-says-it-only-counts
title: A camera too slow to steer says so, and a wrong delay puts itself right
status: open
priority: 2
area: vision
files: [crates/lumap-app/src/editor/panels/steps/camera_slots.rs, crates/lumap-session/src/vision_room_clock.rs, crates/lumap-session/src/vision_clock.rs]
depends: [one-room-many-eyes]
added: 2026-12-22
---
Left from `one-clock-for-all-cameras`. Two things a person would notice once the wall is
watched by more than one camera, which is `one-room-many-eyes`; until then neither is true
in the app, so neither may be said.

1. A camera more than half a second behind the quickest one that sees the same spot helps
   count people and does not steer. Say it where cameras are listed in Rig, under the line
   that gives the lag ("Runs 1040 ms behind the projectors"): "This camera is 1.5 s behind,
   so it helps count people but does not steer the pointer." The limit is
   `STEER_LAG_MAX_SECS`; which camera steers is `Track::steering_camera`. Alone on the wall
   a slow camera does steer, and then nothing is said. A stuck picture is said once on that
   camera's row ("This camera's picture has stopped"): check first what the row's health
   words already say.
2. A delay that is wrong is slid until two cameras fit. `suggest_delay_offset` finds how far,
   and every `Track` carries it as `delay_hints`, but nobody applies it. It is only gathered
   for a camera that is too slow to steer. Apply it a little at a time, never against a delay
   measured by a scan a moment ago, and test it with a delay that grows while the phone gets
   hot.

Where it lives: `crates/lumap-app/src/editor/panels/steps/camera_slots.rs` (the rows),
`crates/lumap-session/src/vision_room_clock.rs` (`RoomClock`, which joins the cameras) and
`vision_clock.rs`.

Done looks like: a UI test reads the sentence in Rig with a quick and a slow fake camera and
does not find it with the slow one alone; a test through `RoomClock` in which a camera's
delay is 0.2 s wrong at first ends with its sights on the person.

## Docs & ADRs to update

- `docs/rig/several-cameras.md`: which camera steers, and what a slow one is still used for.
- `docs/plans/people-and-cameras.md`: the row "Delay grows while the phone gets hot".
- `CHANGELOG.md` and the What's new page of the version it ships in.
- Architecture Decision Record: none expected.
