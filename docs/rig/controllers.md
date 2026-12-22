---
updated: 2026-12-22
related: [sticks-and-rumble.md, ../ambient/controller-lamps.md, ../interactive/players.md, ../interactive/game-mode.md]
---
# Controllers

Connect game controllers, give each one a job, and find them in the room.

Any number of controllers can be on at once, and each does what you choose for it: some are
[played with](../interactive/players.md), some stand in the room
[as lamps](../ambient/controller-lamps.md), some run the show. The controller card (in the
Interactive workspace, and wherever the Game card shows) lists them under **Controllers and
roles**, one small card each.

A card shows the light the controller shows, its name, whether it is a player or a *Lamp*, and its
battery when it is low or charging. Under that are the things people do with it: *Use as a lamp* or *Play with it*,
*Identify*, and for a lamp *Locate*. Everything else is behind *More*: its name, its role in
full, a lamp's own colour, brightness and buzz, how it is connected, how full its battery is,
*Centre its sticks*, and its sticks and triggers as they move. One controller by itself gets one plain card and does
everything.

Sticks that drift, the deadzone and rumble clips: [Sticks and rumble](sticks-and-rumble.md).
A game of your own sets the light bar and rumble over OSC; see
[The game kit](../developers/game-kit.md) for the engine side.

## Which one is which

- **Press any button on it.** Its card lights up and says *Pressed*.
- *Identify* buzzes that controller (even with Vibration off, never in a blackout) and blinks
  its light white while every other light goes dark. Its card says so for the two seconds it lasts.
- Click the name on a card to give the controller a name of its own ("Shelf"). The name stays
  with the controller on this computer, whatever show is open, and the wall, the simulator, the
  scan results and the lab use it too. One with no name is *Pad* and a number, and keeps that
  number when it is switched off and on.
- Right-click a card for *Find it with the camera*, *Rumble it once* (a short buzz, to feel that it
  answers) and *Flash its light* (a short white flash).

## Where controllers come from

- **PlayStation controllers** are reached directly, by USB or Bluetooth: the **DualSense** of the
  PlayStation 5 and the **DualShock 4** of the PlayStation 4. Each has its own light and rumble and is known by its address, so it is the same
  controller in any order and on any port. lumap keeps room for 16; how many a computer's
  Bluetooth keeps up with has not been measured.
- **Xbox controllers** appear by themselves, without light, touchpad or motion. They come through
  **XInput**, the way Windows talks to Xbox controllers. Windows has four places for them, so a fifth cannot be reached: a hint under the cards says so. Windows
  says only which place each is in, and the places can change when they are switched on again. If
  the show has a part for one, its card asks *Is this still Shelf?* and offers *Yes* or *No, it
  is Pad 2*, which swaps the two.
- **DS4Windows**, if you use that program, shows each PlayStation controller a second time as an Xbox
  one, and on its UDP server (port 26760) with its touchpad, battery and address. **UDP** is a quick
  way for programs to send each other small messages. lumap joins them, so one controller
  is one card. With the UDP server off nothing says that the two are the same, so lumap joins them
  once the same three things were pressed on both. Switch the server on later and each controller
  keeps its name, its seat and its part.
- A controller on a cable and on Bluetooth at the same time is one card too.
- Hints under the cards say when something is missing: no controller at all, or one that cannot
  rumble or has no battery reading until something is switched on in DS4Windows.

### Setting up DS4Windows

- **Light bar colours.** Set your DS4Windows profile's Lightbar Mode to **Passthru**, so DS4Windows
  leaves the light alone. Otherwise it paints the light bar blue again after lumap changes it.
- **Touchpad.** Switch on the UDP Server in DS4Windows' settings (`127.0.0.1:26760`) to steer the
  built-in game with the touchpad.
- **Ports.** Leave DS4Windows' own OSC server and sender off, or move them away from ports 9000 and
  9001, so lumap can use those.

## Roles

| Role | What it does |
| --- | --- |
| Player 1 | Plays the built-in game; game rumble (`/game/rumble`) goes to it. |
| Player 2, 3, ... | As many seats as there are controllers. The [built-in games](../interactive/room-games.md#the-games) take up to eight, Room Breaker one. |
| Room lamp | A light in the room with [a place of its own](../ambient/controller-lamps.md). Its triggers pulse the room effects. |
| Show remote | Its buttons fire the controller rules (Automations). Several can be. |
| Off | Ignored, and dark. |

A controller with no role chosen takes the first free player seat and stays in it. With no lamp
chosen the room follows Player 1, and with no Show remote the rules follow Player 1, so one
controller by itself does everything.

Roles are kept with the show (`[[game.controller_roles]]`), lamps' places and settings beside
them (`[[game.lamps]]`), and both undo like any edit. Choosing a seat another controller holds
takes it from that one; any number can be lamps. A show made before there were several lamps
opens with its one lamp where it stood.

## Locate controller

**What it is.** lumap finds a PlayStation controller in the room by its light: every controller's
light goes dark, then this one's turns white for about a second while the camera watches. Games,
the room effects and the Light Bridge use where it stands.

**Where.** *Locate* on the card of each lamp finds that one. One button for all of them is over the
cards, on the camera card, in the scan results and on the Light Bridge: *Locate controller* with no
lamp chosen, *Locate the lamp* with one, *Locate all lamps* with more, and *Cancel locate* while it
runs. *Also locate controller light* on the camera card and in *Quick Scan* does it right after a
scan. With several lamps, see [Controllers as lamps](../ambient/controller-lamps.md).

**What can go wrong.** The button is greyed out until the controller is on, and while a show runs.
When the camera did not see its light, the card says so: turn the light bar toward the camera and
locate it again, or press *Place it*. If the light stays blue, set DS4Windows' Lightbar Mode
to Passthru. An Xbox controller has no light to look for, so you always place it yourself. Locating also
stops when no camera is set up or the camera gives no picture.

**Without a camera.** Press *Place it* on a lamp's card (*Place the controller* with no lamp chosen,
*Place the lamps* with more), point the controller at the spot where it will stand and pull its
trigger. One that cannot point is dragged there on the canvas. *Stop placing* leaves it.
*Clear place*, under *More* and in the card's right-click menu, makes lumap forget where it stood; undo
brings it back. See [Point it at its place](../ambient/controller-lamps.md#point-it-at-its-place).

## Point at a wall (motion pointer & grab)

PlayStation DualSense and DualShock 4 motion sensors let you aim straight across walls like a laser
pointer with zero camera needed:

- **Point & Paint.** In the paint's controls in Design, set *Draw with* to *Controller (hold
  trigger to draw)*. Hold either trigger to draw and let go to rest. When the brush is off your aim,
  point at the middle of the picture and press *Recentre*, or press one of the sticks in: the brush
  is in the middle now, and no line is drawn on the way. The button does it for every controller, a
  stick only for its own. *Brush* chooses how the line looks: *Neon*, *Ink*, *Sparkle* or *Rainbow*.
- **Game Mode pointers.** When Game Mode OSC is running, aimed controllers stream normalized
  coordinates, trigger state, and player colour to Unity/external games on `/lumap/stage/pointer/<n>`
  (and fall back onto `/lumap/point/0` when seat 0 pulls the trigger with no camera light spot).
- **Ambient grab & snap.** With *Grab & move in the room* enabled in Ambient, aim a motion
  controller with `L2`/`R2` - or use any standard controller (`L1`/`R1` to pick an item, stick or
  D-pad to hop between walls, **Cross / A** to drop, **Circle / B** to cancel) - to rearrange
  follower screens and ambient pieces as an undoable edit.
- **Wall controls & spatial gyro audio.** Open radial **Spatial menus** on walls, pins, and pieces
  with your stick, gyro pointer, or hand dwell/pinch, and optionally turn on **Gyro pointer audio**
  so pointing across walls plays a directional stereo/surround sound beam.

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
