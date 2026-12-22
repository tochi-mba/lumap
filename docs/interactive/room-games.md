---
updated: 2026-12-15
related: [each-game.md, game-mode.md, players.md, game-night.md, own-game.md]
---

In multiplayer games the keyboard and first controller share Player 1 until both are used together. Hold one and press the other, or press them within 180 milliseconds. The first stays Player 1 and the second joins as Player 2 until the game restarts.

# The built-in room games

Which games there are, where they are played, and how to move and press in them.

Every game here is played on the room's own mapped surfaces, drawn as light on black, with its
own sounds and controller rumble. Start one from **Interactive -> Game Mode**, from the command
palette, or by its name.

## Where they are played

A surface that covers the whole stage is the backdrop and is left out. When the room has too few
surfaces for a game, lumap splits the biggest. When it has more than the game can use, the
biggest are taken. The status line and the Game Mode card say so when either happens. With
nothing mapped yet, a game lays panels of its own, on the clearest places of the wall when the
companion has looked for them.

After a room scan the games know your real room too. Mote runs along your real shelves, and the ball
of Room Breaker bounces on them on its way down. Whatever a game draws, it never lights clutter the
scan found. Tick *Use only my surfaces* on the Game Mode card, then start the game again, to leave all
of that out.

## How they are played

| To | Controller | Keyboard | Also |
|---|---|---|---|
| Move | Left stick, D-pad, touchpad | Arrows or WASD | Drag on the canvas, the phone remote's Game page |
| Press | Cross / A | Space or Enter | A click on the canvas, *Launch* on the phone |
| Pause, and go on | Options / Start | | *Pause game* and *Resume game*, `/game/pause` and `/game/resume` over [OSC](../reference/osc.md) |
| Start again | Hold Options / Start for a second and a half while it is paused, or Cross / A once it is over | R, once it is over | *Restart game* |
| End the game | Hold Share / Back for a second and a half while it is paused | Escape | *End the game* |

Anybody who plays can pause. The wall says who did and how to go on, and any player's controller goes
on, starts again or ends the game. One press never costs anybody their score.

A **blackout** pauses the game too, so no life and no second is lost in the dark; the music plays on.
Nothing in the game can end the blackout or shine through it. When the light is back, a round that was
being played stays paused until somebody presses Options / Start or *Resume game*.

Up to eight play together, each with a controller. Press any button and you are in: one that is only
switched on is nobody. Everybody has a colour and a shape in the middle of their ring, and their
score is at the top in that colour, after that shape where there is room. The wall names the buttons
of whatever was pressed last: keys, a controller or the phone. Over things that stay dark nothing is lit, so
somebody who stops there sees their ring wait at the nearest edge. Against others every way of steering is as fast, and two who
are as near both get the point.

When a player's controller goes away in the middle of a round, the game waits for it: see
[Players and their controllers](players.md#when-a-players-controller-goes-away).

Tick *Steer with the camera* on the Game Mode card to play with a hand or a small bright light the
camera sees. The camera only opens for a game when this is ticked. It moves your cursor once nothing
else has for four seconds, and stops a second after it loses sight of you. A light plays from when it
first moves, so a lamp in the room plays nothing. The card says so when hands cannot be followed on
this computer, or when the camera's picture is too late for the quick games.

*Game difficulty* (Chill, Normal, Arcade) sets how fast every game is and how forgiving; changing it
starts the game again.

Points that add up over several rounds: [A game night](game-night.md). A game of your own:
[Make your own game](own-game.md).

## The games

| Game | Name | Players | Ends |
|---|---|---|---|
| Room Breaker | `room_breaker` | 1 | Out of lives |
| Light Chase | `light_chase` | 1 to 8 | After a minute |
| Echo the Room | `echo_the_room` | 1 to 8, as a relay | At the first wrong surface |
| Cool Wall | `cool_wall` | 1 to 8 | Out of lives, or one is left |
| Paint the Room | `paint_the_room` | 1 against the computer, or 2 to 8 | After a minute |
| Beat Catch | `beat_catch` | 1 to 8 | After a minute |
| Mote Fetch | `mote_fetch` | 1 to 8, in turns | When you stop |

What happens in each: [the room games, one by one](each-game.md).
