---
updated: 2026-12-22
related: [each-game.md, game-mode.md, players.md, game-night.md, own-game.md]
---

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
scan found. Tick *Use only my surfaces* under *Camera and room* on the Game Mode card, then start the game again, to leave all
of that out.

## Who plays?

A game you choose first asks on the wall who plays. Nobody has to be at the computer for it.

1. Press any button on a controller. Your colour, your shape, your number and your controller's name
   appear on the wall, and the light on the controller takes your colour. The first one in is
   Player 1. Circle (B) leaves again.
2. With a phone, scan the code in the corner and press **Play**. The code is there while the
   [Phone remote](phone-remote.md) runs, on a wall with room to draw it large enough to scan. At the
   computer, `Space` joins.
3. Hold Cross (A), all of you. A ring fills, and the game starts. A phone and the keyboard press once
   instead: that counts for four seconds.

Somebody who is alone holds nothing: the game starts two seconds after they joined. It does not while
another controller is switched on whose player has pressed nothing yet. *Start now* on the
Game Mode card starts at once with those who are in.

No two have the same colour. A phone that has a controller's place moves to a free one, and the
number and the shape say who is who as well as the colour does. A controller that is a lamp or runs the show does
not join, and the wall says so. One that goes out of reach is drawn hollow for five seconds, then its
place is free; the game does not wait for it. Whoever comes later joins the running game with a press.

When nobody comes for a minute the question dims. During a show the wall goes back to the show after two
minutes with nobody in, and two minutes after the end of a game that nobody plays on. A game you change
or start again while it plays does not ask again.

## How they are played

| To | Controller | Keyboard | Also |
|---|---|---|---|
| Move | Left stick, D-pad, touchpad | Arrows or WASD | Drag on the canvas, the phone remote's Game page |
| Press | Cross / A | Space or Enter | A click on the canvas, *Launch* on the phone |
| Start again | Hold Options / Start, or Cross / A once it is over | Space once it is over | Hold *Restart game* (1.5 s) |

`R` always records and never restarts or plays again. On a game night with rounds already counted,
`Escape` asks on the laptop before ending the night (never on the wall), while `Blackout` (`B`)
keeps working.

Up to eight play together, each with a controller, a phone or the keyboard. Press any button and you are
in: one that is only switched on is nobody. When the question on the wall was skipped, the keyboard and
the first controller are one player until both are used within 180 milliseconds; then the second is a
player of their own. Everybody has a colour and a shape in the middle of their ring, and their
score is at the top in that colour, after that shape where there is room. The wall names the buttons
of whatever was pressed last: keys, a controller or the phone. Over things that stay dark nothing is lit, so
somebody who stops there sees their ring wait at the nearest edge. Against others every way of steering is as fast, and two who
are as near both get the point.

When a player's controller goes away in the middle of a round, the game waits for it: see
[Players and their controllers](players.md#when-a-players-controller-goes-away).

Tick *Steer with the camera* under *Camera and room* on the Game Mode card to play with a hand or a small bright light the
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
| Pass it on | `pass_it_on` | 2 to 8, with one controller | One is left |
| Mote Fetch | `mote_fetch` | 1 to 8, in turns | When you stop |

What happens in each: [the room games, one by one](each-game.md).
