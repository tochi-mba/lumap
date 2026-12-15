---
id: game-camera-really-plays
title: Play with a torch or your hand: the camera opens for that, and only for that
status: open
priority: 2
area: game
files: [crates/lumap-app/src/editor/live.rs, crates/lumap-app/src/editor/live_camera.rs, crates/lumap-core/src/game/mod.rs, crates/lumap-session/src/state/room_games.rs, crates/lumap-session/src/state/game_input.rs, crates/lumap-session/src/room.rs, crates/lumap-app/src/editor/panels/steps/game.rs]
depends: []
added: 2026-12-15
---
What is wrong: **The camera as a player does not work.** Seen in code, in both trees:

- **A hand never steers a game**, though `docs/interactive/room-games.md` (the table under "How they are played",
  and Echo the Room) and the running game's own card (`arcade/words.rs:prompt`, Room Breaker and
  Echo) offer it. The hand finder is asked for only by hand painting, a mapped gesture, the hand
  map, learning, or the companion (G `lumap-app/src/editor/live.rs:689`, `:711`). A running game
  is not in that list, so `seen.hands` is always empty in `live_camera.rs:102`. For the same
  reason `/lumap/hand/0` never reaches a Unity game unless one of those happens to be on.
- **The camera opens for every built-in game, and nobody is told** (`live.rs:692-719`), also when
  everybody has a pad. The only switch is a developer's checkbox in the part for game makers,
  "Send what the camera sees to the game (OSC)", which is on from the start
  (`lumap-core/src/game/mod.rs:100`). Unticking it stops the torch (`live_camera.rs:107`) and
  leaves the camera open, its picture used for nothing.
- **A light seen once steers for ever.** `pointer_x` and `pointer_y` are set when a light is seen
  and cleared only when a game starts or stops (`room_games.rs:38-41`). Four seconds after you
  stop pressing, the cursor walks back to where a light was minutes ago (`game_input.rs:130-137`).
  In Echo the Room a still pointer is a press after one second (`echo.rs:177-193`), so a run can
  end by itself while you think.
- **The game's own light may be taken for a torch** (suspected on the wall, the gap is seen in
  code). lumap can tell the light finder what it is projecting, but does so only for painting with
  light (`lumap-session/src/room.rs:951`, `live_camera.rs:218-254`). A game's white cursor, ball
  or flash is a small bright spot over 220, which is what the finder looks for.

Fix: ask for hands when a game runs and somebody chose "torch or hand"; open the camera only then;
give the pointer a time and drop it when it is older than 300 ms plus the measured delay; add the
game's projectors to the known light. Proposal this task.

The plan: The camera really plays.

**What:** the launcher asks "Play with: controllers, phones, a torch or your hand". Choosing the
last opens the camera, and only then.
**Why the user would notice:** waving a hand finally does what the help says, and the cursor stops
walking off.
**How:** the fixes of this task. `live.rs`: `hands |= game_by_camera && hands_missing.is_none()`;
if the hand model is missing, offer it where the choice is made. Pointer with a time in
`game_input.rs`, dropped after 300 ms plus `camera_lag`. The game's projectors added to
`spot_inputs`, so the finder knows the cursor's light. A camera player joins by moving onto a
marked spot on the wall and staying there for two seconds, so a lamp that never moves does not
join. Take the `stream_vision` test out of the built-in path. When `camera_lag` is above 400 ms,
say at the choice: "Your camera is 1.4 s late. Good for Echo the Room and Mote Fetch."
**Files:** `lumap-app/src/editor/{live,live_camera}.rs`, `state/game_input.rs`,
`lumap-session/src/room.rs`, `panels/steps/game.rs`, `docs/interactive/room-games.md`. **Needs:** a scan for a true
place; without one it works roughly, and says so.
**Risk and fallback:** hand finding costs processor time on the weak laptop: run it at 10 a second
in a game, and fall back to the torch if it takes over 60 ms.
**Done when:** a test with a hand in the frame moves the cursor with every checkbox off; with the
hand gone, the cursor stays; no camera opens for a game with pads only.
**Size:** small to medium. **Value:** 4. **Sure:** 5.

Paths: `arcade/` is crates/lumap-core/src/arcade/, `state/` is crates/lumap-session/src/state/,
`panels/` is crates/lumap-app/src/editor/panels/. Read from the code on 2026-12-15 before the
games and the controllers work was merged, not run: line numbers may have moved, so look for the
function's name.
