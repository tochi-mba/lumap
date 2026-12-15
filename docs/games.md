# The built-in room games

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
| Start again | Options / Start | R | *Restart game* |

Up to eight play together, each with a controller. Press any button and you are in: one that is only
switched on is nobody. Everybody has a colour and a shape in the middle of their ring, and their
score is at the top in that colour. Against others every way of steering is as fast, and two who
are as near both get the point.

When a player's controller goes away in the middle of a round, the game waits for it: see
[Players and games](controllers.md#players-and-games).

Tick *Steer with the camera* on the Game Mode card to play with a hand or a small bright light the
camera sees. The camera only opens for a game when this is ticked. It moves your cursor once nothing
else has for four seconds, and stops a second after it loses sight of you. A light plays from when it
first moves, so a lamp in the room plays nothing. The card says so when hands cannot be followed on
this computer, or when the camera's picture is too late for the quick games.

*Game difficulty* (Chill, Normal, Arcade) sets how fast every game is and how forgiving; changing it
starts the game again.

## A game night

Choose *Rounds* on the Game Mode card before you start a game.

| Rounds | What it is |
|---|---|
| *One game* | Every round stands for itself |
| *Best of three* | The same game until somebody has won it twice |
| *Teams* | Player 1, 3, 5 and 7 against Player 2, 4, 6 and 8: the first side to win three rounds |
| *Party* | Five rounds, each of another game. First, second and third get 3, 2 and 1 points |

The result of a round stays on the wall. For two and a half seconds no press counts, and then it
stays until somebody presses. With points, a table follows: left and right choose the next game, and
Cross or Space starts it. Points are for Light Chase, Cool Wall, Paint the Room and Beat Catch, where
everybody has a score of their own.

*Best scores* on the same card lists the ten best of each game at the chosen difficulty. They are kept
on this computer, not in the show, as are the games' sound settings. *Clear the best scores* forgets
them.

## Make your own game

*Make your own game* on the Game card is one sentence with gaps. Pick a game under *Start from*, then
change the words: what everyone must do, when another surface lights, which surfaces take part, what
hurts, what it costs and who wins. *Play this game* puts it on the wall, and it begins again whenever
you change a word.

- Gold is lit. Red, and crossed out, is what hurts.
- It only hurts at the moment the next surface lights. The line at the top says how long that is.
- The first to reach a lit surface has two points, everybody after them one.
- Rules nobody could win are said under the sentence, and do not start.
- No game is longer than five minutes.

Your games are kept with the show, and `Ctrl+K` finds them by name.

## What you hear

Each player's hits sound a little higher or lower, so two catches at once are two sounds. Three notes
start a round and the winner gets a tune. *Pulse under the games* is a soft beat that quickens towards
the end of Room Breaker, Light Chase, Cool Wall and Paint the Room. It stays out while your music
plays, and the music goes down for a moment when a round ends.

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

### Room Breaker

Bricks on your walls, linked warp portals, and a door to unlock and break through. See
[Controllers](controllers.md) for what each difficulty changes. After a room scan, two real corners
clear of your surfaces are the portals when no surface has that role.

### Light Chase

A light runs from surface to surface. Touch it with your ring to catch it, as often as you can.
The controller buzzes harder the nearer you are. The others race you for it.

After a room scan it also runs along real ledges and round your surfaces, and goes out behind the
clutter the scan keeps dark. There it cannot be caught or felt. It comes out at the other side.

### Echo the Room

Three to six surfaces flash one after another, each with its own colour, note and rumble. When it
says it is your turn, go to each in the same order and press. With the camera there is no button: hold a hand still on
the surface for a second, then move off it. Every round adds one more step. One wrong surface
ends the run, and the right one blinks. Several play it as a relay: each step is the next player's,
and the top line says whose it is.

### Cool Wall

Surge after surge, your surfaces heat up one after another, from amber to red. Be on one that
stayed cool when the surge strikes: a hot surface, or the bare wall, costs a life. The surface
you stand on always heats, so you have to move, and there is always time to reach a cool one.
Each player's controller throbs and its light bar turns red with the heat under them. With others,
the last one standing wins.

### Paint the Room

Your brush floods the surface it is on with your colour, and the paint spreads for as long as you
stay. You can paint over the other colour. After a minute whoever holds the most wall wins: the
score is how much of the mapped wall you hold, in per cent, so a big surface counts for more than
a small one. Alone, you play against a computer painter that is slower the easier the difficulty. With
others, everybody has a brush and the computer none.

### Beat Catch

Notes fall down your surfaces and reach the gold bar near the bottom of each on the beat. Be under
a note when it lands to catch it. Press at that moment and it counts double. Wide surfaces have
several lanes. The first note of each bar is bigger and gold.

The beat is the song's while one from the soundtrack plays that lumap has listened to (making a
show, or finding its tempo, listens to it). With no such song the game keeps a steady beat of its
own, ticks it, and says so on the wall before you start. Everybody catches
for their own score.

### Mote Fetch

A calm one. Aim, then press to throw a ball of light. It comes down through your aim, bounces on
the tops of your surfaces, and Mote runs along the ledges and brings it back. The score is
fetches in a row: a ball that leaves the stage starts the count again. The longer the row, the
more your aim sways (not at Chill). With the camera, a hand throws by holding still for a little over a second.
Several take turns at throwing, for one score. Flat tops work
best: a surface whose top is steep is not used while there is a flatter one.

## Related

- [Controllers](controllers.md): seats, the deadzone, rumble, and the controls over the canvas.
- [Game development kit](game-dev-kit.md): your own game from Unity or another engine.
