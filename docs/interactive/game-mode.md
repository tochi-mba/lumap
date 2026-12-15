---
updated: 2026-12-15
related: [../rig/controllers.md, ../developers/game-kit.md]
---
# Game Mode and Room Breaker

Play the built-in game on your wall.

## Playing the built-in game from the editor

**Interactive -> Game Mode** opens with the Arcade launcher: a tile for each game (*Play Room
Breaker*, and *Connect your own game* for a Unity or other engine over Spout), and *Game sound
volume* for the game's sound effects. While Room Breaker has the wall a banner sits over the
canvas: score, wave and lives, *Launch*, *Pause game* / *Resume game*, *Restart*, *Mute SFX*
(its own mute, apart from the show's sound; a blackout mutes it too) and *Exit to wall*, which
ends the game and gives the wall back to your surfaces through the stage's one owner.

- *Room Breaker difficulty* (`/game/difficulty`, kept with the show): **Chill** (the default,
  for anyone) starts the ball slow (0.38 of the wall's height a second, never past 0.7), speeds
  it up only per wave, gives the wide paddle and five lives, draws a faint line where the ball
  will land, and eases the paddle along from the stick (a light push is fine control).
  **Normal** plays as Room Breaker always did; **Arcade** is faster with a narrower paddle.
  Changing it while the game plays starts it again at wave 1.
- Starting, restarting or resuming the game lets go of the editor's keyboard focus, whichever
  button, menu or palette entry did it, so Space and the arrows reach the game.
- Pressing or dragging on the canvas steers the paddle to the pointer; a click launches a
  waiting ball. With the game on one surface, the pointer is placed through that surface's
  perspective, and the other projector steers nothing.
- Going to the **Design** workspace pauses the game, and the canvas says so instead of
  quietly taking your clicks; *Resume game* plays on there.
- The *Edit on the wall* handles leave the projector windows while the game plays and come
  back when it ends.
- A *Game surface* that no longer exists, or sits on a projector that is switched off, plays
  the game across the whole stage instead of on nothing.
