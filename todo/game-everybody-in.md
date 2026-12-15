---
id: game-everybody-in
title: Press any button to join: up to eight players, each with a colour, a shape and a place
status: open
priority: 1
area: game
files: [crates/lumap-session/src/state/room_games.rs, crates/lumap-sources/src/banner/paint.rs, crates/lumap-core/src/arcade/chase/mod.rs, crates/lumap-session/src/state/beat.rs, crates/lumap-session/src/state/game.rs, crates/lumap-core/src/arcade/types.rs, crates/lumap-app/src/editor/panels/steps/game.rs, crates/lumap-core/src/arcade/games.rs]
depends: []
added: 2026-12-15
---
The small part, that a controller nobody has touched does not play, is being done with the five
room games. Here every game learns to take more than two.

What is wrong: **Being switched on counts as playing, and two is the most.** What people meet, all
seen in code:

- **You play Mote Fetch alone with a second pad lying on the shelf, switched on.** After your
  first throw it is the shelf's turn, for ever. Space, your pad and the phone do nothing, and the
  wall shows only a blue dotted line, no words. G `lumap-core/src/arcade/mote.rs:222-240`: `two`
  is "a second pad is connected", every other throw is Player 2's, and only Player 2's button
  throws. `player2_aim` answers for any connected pad (G
  `lumap-session/src/state/room_games.rs:94-117`).
- **You play Cool Wall alone with that pad on.** It joins, stands still, loses its lives, and your
  game ends when it is out (G `cool.rs:129`, `:279-290`). In Paint the Room it takes the
  computer's place, so you have no opponent (G `paint.rs:166`, `:175`).
- **A battery dies.** In Cool Wall, Light Chase, Paint and Beat Catch the second player stays in
  the game as a statue (`cool.rs:129`, `chase/mod.rs:338-341`, `paint.rs:175`, `beat.rs:210-212`).
  For Player 1 `apply_gamepad` only forgets the buttons (G `state/game.rs:816-820`). Nothing
  pauses, nothing is said.
- **A third friend.** `ArcadeInput` has one `player2` (`arcade/types.rs:97`), the shared table has
  two cursors and two rumbles (`table.rs:235`, `:240`), the score has one `rival_score`
  (`types.rs:151`).
- **One pad and the keyboard** are the same player: both are merged into Player 1.

Fix now, small: a pad counts as Player 2 only after it has pressed something since the game
opened, and stops counting when it is gone. Keep that answer in one place
(`room_games.rs:player2_aim`), so all games follow it. Fix well: this task and
the game that waits for a lost player (`state/game_players.rs`, built).

What is wrong: **Player 1 has the better game.** Seen in code. A finger on the touchpad moves the
cursor at 2.4 heights a second, a stick at 0.75, and Player 2 has only a stick (`table.rs:15-17`,
`types.rs:115-123`). Pressing while pointing makes the cursor jump there (`table.rs:298-303`).
Ties go to Player 1 (`paint.rs:285`, `chase/mod.rs:425-430`). Fix: one speed for every way of
steering, no jump in a game of two, and a tie gives both the point or leaves the paint as it was.

What is wrong: **The launcher does not help a host choose.** Seven equal tiles with no picture,
and no line that says how many can play or who is here. The difficulty, the sound route and the
developers' part sit in the same card (`panels/steps/game.rs:88-163`). No picture in `docs/images`
shows a game. See the ideal screen.

The plan: Everybody in.

**What:** choosing a game opens a join screen on the wall. Press any button on any pad and your
colour, your shape and your name appear. The game starts when everybody who joined holds Cross, or
the host presses Play.
**Why the user would notice:** five friends, five colours, nobody asks "which one am I?", and a
pad on the shelf stays out.
**How:**
- New `lumap-core/src/arcade/players.rs`: `MAX_PLAYERS = 8`, `PLAYERS: [Look; 8]` (colour, shape,
  colour's name). `table.rs` `P1`/`P2`, C's `seat_rgb`, the score chips and the phone page all
  read this list. A shape as well as a colour, for people who mix up red and green.
- `ArcadeInput` keeps its fields for Room Breaker and gains `players: [Option<PlayerInput>; 8]`,
  where `PlayerInput` is `{ move_x, move_y, pointer: Option<[f32; 2]>, press }`. A fixed array
  keeps the type `Copy`. `Table.hands`, `rumble` and the scores become arrays of 8 with a `here`
  flag. `RoomGame` gains `players() -> (least, most)`, `take_rumble(player)` and `light(player)`.
- The session owns who plays: `state/roster.rs` maps a `PlayerKey` (`Pad(id)`, `Phone(n)`,
  `Keyboard`, `Pointer`) to a place. A key enters only by pressing. Keyboard and pads are separate
  players from the second one on.
- `arcade/lobby.rs` draws the join screen with the same canvas as the games. One pad alone: press,
  then a two second count, and it starts, so playing alone costs no extra click.
- Order: Light Chase, Cool Wall and Paint to 8 first (they are loops over two already), then Beat
  Catch and Mote Fetch (turns), Echo as a relay. Room Breaker stays at one, and its tile says so.
**Files:** `arcade/{types,table,games,players,lobby}.rs`, the game files,
`state/{room_games,game,roster}.rs`, `lamps.rs`, `game.rs` (panel). **Needs:** both workers'
branches merged.
**Risk and fallback:** eight cursors crowd a small wall. Allow as many as the surfaces carry and
say "Room for 4 on this wall". Do it game by game; a game not yet changed takes the first two who
joined.
**Done when:** a test seats five fake pads, one idle pad is never in a game, and Light Chase ends
with five scores; on the wall each pad's light is the colour of its cursor.
**Size:** large. **Value:** 5. **Sure:** 5.

The ideal screen.

Interactive opens with the people, then the games. One accent button on the whole screen.
Everything else is a plain card (`RAISED`, `LINE`).

```
 INTERACTIVE
 Who is playing                                             [ Show the code for phones ]
 (o) Orange  pad 1   82%     (^) Blue  Sam's phone     (+) press any button to join

 Games                                        for 1 to 8 on this wall: 5 surfaces, 2 ledges
 +-----------------+ +-----------------+ +-----------------+ +-----------------+
 | [moving picture]| | [moving picture]| | [moving picture]| | [moving picture]|
 | Cool Wall       | | Light Chase     | | Hold that shape | | Mote Fetch      |
 | 1 to 8 - 1 min  | | 1 to 8 - 1 min  | | no controllers  | | 1 to 8, in turn |
 +-----------------+ +-----------------+ +-----------------+ +-----------------+
 | Echo the Room   | | Paint the Room  | | Beat Catch      | | Make your own   |
 +-----------------+ +-----------------+ +-----------------+ +-----------------+

 One game | Best of three | Teams | Party                            [ PLAY COOL WALL ]
 > Difficulty, sound          > Play with a torch or your hand       > For game developers
```

- The pictures are the games' own drawing, run by a bot on **this** room's surfaces, two a second,
  only while seen.
- A tile that cannot be played says why, on the tile: "Needs two players", "Needs a camera and a
  scan".
- Nobody here: "Switch on a controller, scan the code with a phone, or use the arrows and Space."
- While a game runs the same place shows each player's chip with score and battery, then Pause,
  Next game, Stop. If a player is away their chip is hollow and says "away".
- Narrow window: tiles go to two in a row, then one, and Play stays at the bottom edge.
- Each chip and tile has a spoken name ("Orange, pad 1, 82 percent, playing", "Cool Wall, 1 to 8
  players").

On the wall: the colours and names at the join screen, the code in the corner while joining, "3,
2, 1", one score per player at the top in their colour, "Blue is away" when it happens, then the
result, held, with the table and "Next: Paint the Room". The button named is always the one in the
hand: Cross, A, Tap or Space.

Paths: `arcade/` is crates/lumap-core/src/arcade/, `state/` is crates/lumap-session/src/state/,
`panels/` is crates/lumap-app/src/editor/panels/. Read from the code on 2026-12-15 before the
games and the controllers work was merged, not run: line numbers may have moved, so look for the
function's name.
