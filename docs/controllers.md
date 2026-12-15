# Several controllers, lamps, roles and haptic clips

Any number of controllers can be on at once, and each does what you choose for it: some are
played with, some stand in the room as lamps, some run the show. The controller card (on the
Interactive step, and wherever the Game card shows) lists them under **Controllers and roles**,
one small card each.

A card shows the light the controller shows, its name, whether it is a player or a *Lamp*, and
its battery. Under that are the things people do with it: *Use as a lamp* or *Play with it*,
*Identify*, and for a lamp *Locate*. Everything else is behind *More*: its name, its role in
full, a lamp's own colour, brightness and buzz, how it is connected, *Centre its sticks*, and
its sticks and triggers as they move. One controller on its own gets one plain card and does
everything, as it always did.

A game of your own sets the light bar and rumble over OSC; see
[The Complete Game Kit](game-dev-kit.md) for the engine side.

## Which one is which

- **Press any button on it.** Its card lights up and says *Pressed*.
- *Identify* buzzes that controller (even with Vibration off, never in a blackout) and blinks
  its light white while every other light goes dark.
- Click the name on a card to give the controller a name of its own ("Shelf"). The name stays
  with the controller on this computer, whatever show is open, and the wall, the simulator, the
  scan results and the lab use it too. One with no name is *Pad* and a number, and keeps that
  number when it is switched off and on.

## Controllers as lamps

1. Press *Use as a lamp* on the card of each controller that stands in the room. It glows with
   the room's colour and lights the wall round it. It never becomes a player, whatever leans on
   its buttons, until you press *Play with it*.
2. Stand the lamps where the camera sees their lights and press *Locate all lamps*. Every light
   goes dark, then each lamp is lit white on its own for about a second while the camera finds
   it. Your colours come back afterwards, also when you cancel, when one is not found, when one
   is unplugged half way and when lumap closes.

Each lamp has a place of its own, kept with the show, so the next day they are lamps in their
places as soon as they are switched on, in any order. Every room effect that lights the wall
round the controller does it for every lamp, and an arc in the Tesla coil buzzes only the lamp
it struck. The Light Bridge lights all lamps in step.

Deleting a surface leaves a lamp where it stands. Deleting its projector, or the scan it was
located with, forgets the place. A controller that was located and never made a lamp is one you
hold: its place is forgotten when the show is opened again. Make it a lamp to keep it.

| What you see | What it means | What to do |
| --- | --- | --- |
| *Not located yet* | Nothing on the wall knows where it stands. | *Locate* on its card, or *Locate all lamps*. |
| *It was moved since it was located* | It was carried off or tipped over. | *Locate again*. |
| *lumap cannot reach a light on it* | An Xbox controller has no light, and another app may be holding a PlayStation one. | *Place it by hand*, then click where it stands on the picture of the wall (Escape stops). |
| *Stands outside every projector's light* | The camera saw it where no projector reaches. | Nothing, or move it: it glows, and nothing is drawn round it. |
| *Battery low* | It may go out soon. | Plug it in. It keeps its place if it goes out. |
| *Not here now* | The show has a part for it and it is not switched on. | Switch it on, or *Forget it*. |

Two lamps close together are told apart because only one is lit at a time. Under *More* a lamp
can have its own colour (untick *Glow with the room's colour*) and brightness, and *Buzz when an
arc strikes it* can be switched off for one that might shake itself off its shelf.

Parts and places hold still while a show runs; they change again when it stops.

## Where controllers come from

- **PlayStation controllers** (DualSense, DualShock 4) are reached directly, by USB or
  Bluetooth. Each has its own light and rumble and is known by its address, so it is the same
  controller in any order and on any port. lumap keeps room for 16; how many a computer's
  Bluetooth keeps up with has not been measured.
- **Xbox controllers** (XInput) appear on their own, without light, touchpad or motion. Windows
  has four places for them, so a fifth cannot be reached: a hint under the cards says so. Windows
  says only which place each is in, and the places can change when they are switched on again. If
  the show has a part for one, its card asks *Is this still Shelf?* and offers *Yes* or *No, it
  is Pad 2*, which swaps the two.
- **DS4Windows** shows each PlayStation controller a second time as an Xbox one, and on its UDP
  server (port 26760) with its touchpad, battery and address. lumap joins them, so one controller
  is one card. With the UDP server off nothing says that the two are the same, so lumap joins them
  once the same three things were pressed on both. Switch the server on later and each controller
  keeps its name, its seat and its part.
- A controller on a cable and on Bluetooth at the same time is one card too.
- Hints under the cards say when something is missing: no controller at all, or one that cannot
  rumble or has no battery reading until something is switched on in DS4Windows.

## Roles

| Role | What it does |
| --- | --- |
| Player 1 | Plays the built-in game; game rumble (`/game/rumble`) goes to it. |
| Player 2, 3, ... | As many seats as there are controllers. Room Breaker and Echo the Room are for one player, the other [games](games.md) for one or two. |
| Room lamp | A light in the room with a place of its own: see above. Its triggers pulse the room effects. |
| Show remote | Its buttons fire the controller rules (Automations). Several can be. |
| Off | Ignored, and dark. |

A controller with no role chosen takes the first free player seat and stays in it. With no lamp
chosen the room
follows Player 1, and with no Show remote the rules follow Player 1, so one controller on its own
does everything. When every controller is something else, nobody plays with one: the keyboard
still does (arrow keys and Space).

Roles are kept with the show (`[[game.controller_roles]]`), lamps' places and settings beside
them (`[[game.lamps]]`), and both undo like any edit. Choosing a seat another controller holds
takes it from that one; any number can be lamps. A show made before there were several lamps
opens with its one lamp where it stood.

## Players and games

Each player has a colour, the same on the wall and on the light of their controller: orange,
blue, green, pink, and others after that. What a game shows on the light bar (a hit, a win)
shows on Player 1's controller too, also while the room has lamps.

A built-in game takes the controllers in the first seats. With more players than it has places
for, a line over the cards says who plays; the others take over when a place is free.

**When a player's controller goes away** (a flat battery, a controller carried out of reach) a
built-in game holds still, and the wall and the bar over the canvas say who is missing:

- Switch it on again. The game goes on three seconds later, with the player in their own seat.
- Or play on: press *Play without Pad 2* in the bar, or hold Cross (A) for a second on another
  player's controller. When it was Player 1 who left, Space plays on with the keyboard, or the
  next player takes that seat. Everybody else keeps their seat, their colour and their score.
- While a show runs the game waits five seconds, then plays on by itself.

Only somebody who has played is waited for: a controller that is switched on and never touched is
nobody's. One that is lost three times within a minute is not waited for again. Nobody changes seats
while a built-in game runs; without one, a seat is kept for 20 seconds, and the controller is listed
under *Not here now* until then. *Give its seat away* ends that at once.

## Lamps over OSC and in the lab

- `/game/lamp/<number>/rgb` (a colour's name, `#rrggbb` or `r,g,b`; `room` to follow the room
  again), `/game/lamp/<number>/follow` (0 or 1), `/game/lamp/<number>/brightness` (0 to 1) and
  `/game/lamp/<number>/rumble` (0 or 1) set one lamp. Its number is under *More* on its card. `/lightbar/...` sets the room's colour, which
  every lamp without a colour of its own follows.
- `POST /lab/locate_controller` locates every lamp, or one with `{"pad": "Shelf"}`; see
  [The lab](lab.md).

## Haptic clip studio

A clip is a rumble shaped over time: keyframes for the heavy (left) and light (right) motor,
each reached by a step, a ramp or a smooth ease, gated by a pulse rate with its own duty
cycle. Pick a preset (Tap, Heartbeat, Ramp up, Fade out, Engine, Sweep left to right,
Thunder), set the pulse rate and duty, watch both curves, and *Play clip* on Player 1 at the
Vibration strength. Games and OSC play a preset, or a clip
saved with the show, with `/game/rumble clip:<name>`, for example `clip:heartbeat`. Case does
not matter, and a saved clip wins over a preset of the same name.

## The deadzone

Sticks reach lumap raw; the one *Stick deadzone* (`/game/deadzone`, default 15 %) is applied
where they are read. Earlier versions also cut a fixed 15 % first, so a stick now answers a
little sooner off centre.

The controller card prints the sticks as games read them (after the deadzone), with the raw
left stick small and grey beside them, and lights a stick only once it leaves the deadzone ring.

## Centre sticks: a worn stick that never comes back to the middle

A worn stick rests off centre (a DualShock 4 left stick resting at Y +0.15 is common) and sits
on the edge of the deadzone, so it nudges the paddle by itself. Let go of the controller and
press *Centre sticks* on the controller card: lumap reads where each stick rests for about a
second and takes that off every reading from then on, before the deadzone, stretched so a full
push still reaches the end both ways. The rest is kept per controller (by its id) in this
computer's settings file, not in the show. Centring refuses while a stick is pushed past a
third of its travel or a button or trigger is held. When a stick holds one value off the middle
for five seconds with nothing pressed, the card says so (*Left stick drifts (rests at +0.15)*)
beside the *Centre sticks* button.

## Playing the built-in games from the editor

What each game is and how to move and press in it: [the built-in room games](games.md).

**Interactive -> Game Mode** opens with the Arcade launcher: a tile for each game (*Play Room
Breaker*, *Play Light Chase* and so on, and *Connect your own game* for a Unity or other engine
over Spout), and *Game sound volume* for the game's sound effects. While a game has the wall a
banner sits over the canvas: its score and what else it counts, *Launch*, *Pause game* / *Resume game*, *Restart*, *Mute SFX*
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

## What only a real controller shows

These were built against fake pads and recorded packets; check them on the rig:

- Three or more controllers at once, some as lamps: each with its own card, light, rumble and
  triggers, and each lamp found by the camera by its own light.
- How many PlayStation controllers one Bluetooth adapter keeps up with.
- A controller on a cable and on Bluetooth at once, and one that DS4Windows shows as well, each
  being one card.
- A DualSense's light bar over USB and over Bluetooth (lumap builds the report; DS4Windows
  still gives it rumble and buttons).
- Moving between steps without the controller helper restarting (it is kept two minutes after
  nothing needs it).
