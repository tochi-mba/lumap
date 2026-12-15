---
id: point-with-the-controller
title: Hold a trigger and draw on the wall with a controller, with no camera
status: open
priority: 2
area: vision
files: [crates/lumap-session/src/state/pad_motion.rs, crates/lumap-session/src/room.rs]
depends: []
added: 2026-12-15
---
Colours come from the one list of player colours (arcade/players.rs in game-everybody-in), so a
pad has one colour everywhere.

The plan: Point with the controller.

**What:** Hold a trigger and aim a spot of light at the wall with a controller, at once, with no
camera.
**Why the user would notice:** It answers as fast as a game, from the sofa, in the dark. It is the
cure for a slow phone.
**How:** Turning speed moves the spot: turning round the direction of gravity moves it sideways,
tilting moves it up and down. By default 30 degrees crosses the wall, with one slider. While the
trigger is up the spot rests, so the hand can be brought back; pressing the stick centres it.
Calibrate only when the pad lies still on a table for 2 s, and offer *Set it down to steady it*.
Each pad has its own colour, the one its light bar already shows, so who is who needs no camera.
The spot goes to: painting (new input *Controller* beside hand and light), the paddle and other
games, "hold here" buttons (7), moving a corner of the map. With a scan the spot travels over the
mapped surfaces in metres, so it moves evenly; without one, over the picture.
**Files:** new `core/pad_pointer.rs` (pure: speeds in, position out);
`session/state/pad_motion.rs`; `session/room.rs` (`pen_position`); `core/project`
(`PaintInput::Controller`); the Paint panel.
**Needs:** a controller whose gyroscope lumap reads (its PlayStation and DSU paths do; for others
the choice is greyed, with the reason).
**Risk and fallback:** Drift: the resting trigger hides it, and the stick always works too. Later
the camera can correct it from the light bar, as PlayStation Move joined a slow, true camera with
quick sensors ([PS Move
API](https://www.vr.tuwien.ac.at/publications/ps-move-api-a-cross-platform-6dof-tracking-framework-2013/),
extract).
**Done when:** Tests: turning 30 degrees and back ends within 1 % of the start; held tilted by 45
degrees, sideways stays sideways; a pad on a table for 5 minutes moves nothing. Visible: two
people draw in two colours with no camera plugged in.
**Size:** medium. **Value:** 5. **Sure:** 4.

Paths: `core`, `session`, `app`, `sources`, `vision` stand for crates/lumap-core/src and so on.
Read from the code on 2026-12-15, not run: line numbers may have moved.
