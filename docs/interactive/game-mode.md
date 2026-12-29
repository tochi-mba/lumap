---
updated: 2026-12-22
related: [room-games.md, players.md, ../rig/controllers.md, ../developers/game-kit.md]
---
# Game Mode and Room Breaker

Play a built-in game on your wall.

## Playing the built-in games from the editor

What each game is and how to move and press in it: [the built-in room games](room-games.md).

Choosing a game puts a question on the wall first: [who plays?](room-games.md#who-plays). While it
stands there, the button on the card is *Start now*, and *Start the game* in the bar over the
canvas: both start with those who are in.

**Interactive -> Game Mode** opens with the people: a chip for each controller with its player's
shape, colour and name, and *low battery* when it is. With nobody there it says how to join. Below
stands a tile for each game, your show's own among them. The picture on a tile is that game on your
own surfaces, playing by itself. The pictures stand still during a show, while the battery is saved,
and when you ask for less movement in the settings. A game that cannot be played says why on its
tile.

Click a tile to choose it, then press *Play Light Chase*, or whichever it is; a double click does
both. *Connect your own game* is for a Unity or other engine over Spout. *Difficulty and sound* holds
*Game difficulty*, *Game sound volume* and where the sounds play. *Camera and room* holds *Steer with
the camera* and *Use only my surfaces*.

While a game plays, the chips have everybody's score, and somebody whose controller went away has a
hollow one that says so. *Pause* holds the game still. *Next game* opens the next one in the list
that has a place for everybody, with everybody in it already. While a game has the wall a banner
sits over the canvas: its score and what else it counts, *Launch*, *Pause game* / *Resume game*, *Restart*, *Mute game sounds*
(its own mute, apart from the show's sound; a blackout mutes it too) and *Exit to wall*, which
ends the game and gives the wall back to your surfaces through the stage's one owner.

- *Game difficulty* (`/game/difficulty`, kept with the show), in Room Breaker: **Chill** (the default,
  for anyone) starts the ball slow (0.38 of the wall's height a second, never past 0.7), speeds
  it up only per wave, gives the wide paddle and five lives, draws a faint line where the ball
  will land, and eases the paddle along from the stick (a light push is fine control).
  **Normal** plays as Room Breaker always did; **Arcade** is faster with a narrower paddle.
  The other games are slower and more forgiving in Chill and faster in Arcade. Changing it while
  a game plays starts it again.
- Starting, restarting or resuming the game lets go of the editor's keyboard focus, whichever
  button, menu or palette entry did it, so Space and the arrows reach the game.
- Pressing or dragging on the canvas steers the paddle or the cursor to the pointer; a click
  launches a waiting ball, starts a round, or presses where the game has something to press. With the game on one surface, the pointer is placed through that surface's
  perspective, and the other projector steers nothing.
- Going to the **Design** workspace pauses the game, and the canvas says so instead of
  quietly taking your clicks; *Resume game* plays on there.
- The *Edit on the wall* handles leave the projector windows while the game plays and come
  back when it ends.
- A *Game surface* that no longer exists, or sits on a projector that is switched off, plays
  the game across the whole stage instead of on nothing.
- Going live while a built-in game runs asks **End the game and start the show?** before taking
  the wall. **End game and start show** confirms and stops the game; **Keep playing** or `Escape` keeps the game
  running. Starting a built-in game while a live show runs uses the matching confirmation
  (**End the show and start the game?**), with **End show and start game** and **Keep show live**, and remote or API commands still refuse to replace a
  running show. Blackout (`B`) works immediately while either question is open, and `Space` does
  not dismiss the question or launch a ball.

## Sound and steering

- *Game sounds* chooses where the effects play: *Room speakers*, or *Controller (USB only)* for the
  small speaker in the controller. That works only with the cable in; without it they stay in the room.
- *Tilt the controller to steer* moves the paddle when you tilt a PlayStation controller sideways.

## Your own game

With a game of your own on the wall, *Game surface* says where its picture goes: *All surfaces
(stage)* spreads it over everything you mapped, or pick one surface. *Fallback to Ambient when game
closes* shows the ambient scene when the game stops, and not a black wall.

Game Mode for your own game switches on and off the same way wherever you ask: *Connect your
own game*, the wall line's *Stop game mode*, `/game/enabled 1` or `0` over OSC, and the
lab. Switching it on takes the wall from a built-in game and the ambient scene and starts
listening for your game's Spout picture; switching it off lets go of both. While you edit, the
switch from the app or the lab is one step in Undo, and Undo brings the wall and the picture
back with it; from OSC, MIDI, the phone or a rule it leaves no step. During a show the switch
lasts until you leave show mode: the show is not marked as changed, saving keeps what the show
says, and leaving show mode puts Game Mode back the way the show has it. A cue GO, the
countdown, the playlist and a resume never end a game the show itself has on. The status line
says where it stands, for example
"Game Mode is on: waiting for the Spout sender "lumap-game"." On a computer without Spout it says the
picture will not arrive.

A message lumap cannot use is refused, and the reason goes on the status line and, as text, to
`/lumap/refused` on your controller's OSC feedback. `/game/enabled` takes 1 or 0 (also `on`,
`off`, `true` and `false`). The numbers in `/game/sound/place`,
`/lumap/stage/audio/sfx_at` and `/lumap/stage/audio/emitter_pos` must be plain numbers: `nan`,
`inf` or a word in their place refuses the message, for example "/game/sound/place takes plain
numbers, and "nan" is not one." The refusal quotes at most 32 characters of what was sent. Placed game sounds play on the room's one sound mixer, and a
sound asked for in the first moment after lumap starts, before it knows whether `ffplay` is
there, is skipped instead of holding up the picture.

### Vision OSC payloads

The first time a show asks to send Game Mode messages or stream vision to a host and port (including `127.0.0.1`, `localhost` or `[::1]` on this computer), lumap asks a person at this computer before following hands or lights for the game or sending OSC there.

While Game Mode streams vision over UDP (port `9001` by default), lumap sends every tracked hand,
light spot and zone, and a touch for somebody staying in a zone, in one steady format:

| Address | Arguments | Notes |
|---|---|---|
| `/lumap/hand/<n>` | `[x, y, pinch, seen, z_m, confidence]` | Camera space (`n = 0..11`, capped at 12 hands / 6 people). First 3 floats match legacy `/lumap/hand/0`; `z_m` is `0.0` for 2D webcams. |
| `/lumap/stage/hand/<n>` | `[x, y, pinch, seen, z_m, confidence]` | Stage space (`0..1`), matching `stage.json`. Sends `seen = 0` once when a hand leaves. |
| `/lumap/stage/touch/<id>` | `[x, y, depth_m_or_strength, touching]` | Somebody staying in a camera zone, sent at the middle of the stage (`x` and `y` are `0.5`; `touching = 1` while they stay, `0` once when they leave). Touches from shadows, two cameras or a depth sensor are planned. |
| `/lumap/stage/viewer/0` | `[x, y, z, yaw, pitch, seen]` | Planned, not sent yet: a viewer's eye pose from a depth sensor (`yaw` and `pitch` in radians; `seen = 0` once when lost). |
| `/lumap/stage/pointer/<n>` | `[x, y, aiming, trigger, r, g, b]` | Gyro controller pointer (`n = 0..7`) with player lightbar RGB (`0..1`). Mirrors seat `0` onto `/lumap/point/0` when trigger is held and no camera torch/laser spot is active. |
| `/lumap/stage/point/0` | `[x, y, strength, seen]` | Brightest moving spot on the stage. |
| `/lumap/point/0` | `[x, y, strength]` | Brightest moving spot in the camera's picture. |
| `/lumap/zone/<id>` | `[value]` | Movement or presence in a camera zone (`0..1`). |

When the game asks to send hand movement to its game port, choose **Allow for this show** to
share it for this session or **Keep off** to leave it disabled.
