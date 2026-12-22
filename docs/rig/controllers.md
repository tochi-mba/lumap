---
updated: 2026-12-22
related: [sticks-and-rumble.md, ../ambient/controller-lamps.md, ../interactive/players.md, ../interactive/game-mode.md]
---
# Controllers

Connect game controllers, give each one a job, and find them in the room.

Any number can be on at once. Some are [played with](../interactive/players.md), some stand in the room
[as lamps](../ambient/controller-lamps.md), some run the show.

**Before you start:** charge the controllers and pair them with this computer, or plug them in. If you use
DS4Windows, [set it up](#setting-up-ds4windows) first.

## Give each controller a job

1. Open **Interactive** and find **Controllers and roles**. Each controller has a small card.
2. Press the PS or Xbox button on a controller. It shows up by itself.
3. Press any button on it. Its card says "Pressed", so you know which one is in your hand.
4. Click the name on the card to give it a name of its own, such as "Shelf".
5. Press **Use as a lamp** or **Play with it**. For any other job, press **More** and choose a **Role**.

**You should see:** the job on the card: a player's number, "Lamp" or "Show remote". The line at the top
counts them.

One controller by itself gets one plain card and does everything. For that one, a lamp is under **More**, in
**Role**.

**If it goes wrong:**

- No controller is listed: read the hint under the cards. It says what is missing.
- A role cannot be changed: a show is running. Stop it first.
- [Sticks that drift, the deadzone and rumble clips](sticks-and-rumble.md)

## Roles

| Role | What it does |
| --- | --- |
| Player 1 | Plays the built-in game. The game's rumble goes to it. |
| Player 2, 3, ... | As many seats as there are controllers. The [built-in games](../interactive/room-games.md#the-games) take up to eight, Room Breaker and Pass it on one. |
| Room lamp | A light in the room with [a place of its own](../ambient/controller-lamps.md). Its triggers pulse the room effects. |
| Show remote | Its buttons fire the controller rules (Automations). Several can be. |
| Off | Ignored, and dark. |

A controller with no role chosen takes the first free player seat and stays in it. Choosing a seat that
another controller holds takes it from that one. With no lamp chosen the room follows Player 1, and so do the
rules when there is no Show remote.

## What a card has

| On the card | What it does |
| --- | --- |
| **Identify** | Buzzes that controller, even with **Vibration** off, and blinks its light white while every other light goes dark. Greyed out in a blackout |
| **Locate** | Finds a lamp by its light, through the camera |
| **Place it** | You point the controller at the spot instead |
| **More** | Its name and role, a lamp's own colour, brightness and buzz, how it is connected, its battery, **Centre its sticks**, and its sticks and triggers as they move |

Right-click a card for the same and a little more: **Its role**, **Its lamp**, **Find it with the camera**,
**Rumble it once** (a short buzz, to feel that it answers) and **Flash its light**.

The name stays with the controller on this computer, whatever show is open. One with no name is **Pad** and a
number, and keeps that number when it is switched off and on. A controller that is part of the show but not
switched on is listed under "Not here now", where you can **Forget it** or **Give its seat away**.

## Locate controller

lumap finds a PlayStation controller in the room by its light. Games, the room effects and the Light Bridge use
where it stands.

1. Stand the controller where it will stay, with its light bar toward the camera.
2. On its card, press **Locate**. Every controller's light goes dark, then this one turns white for about a
   second.

**You should see:** "Located" beside it.

One button for all of them is over the cards, on the Camera card, in the scan's results and on the Light Bridge:
**Locate controller**, **Locate the lamp** or **Locate all lamps**, by how many lamps there are. **Cancel locate**
stops it. Tick **Also locate controller light** before a scan to do it right after.

Without a camera, or with an Xbox controller, which has no light to look for:

1. Press **Place it** on a lamp's card, or **Place the controller** over the cards.
2. Point the controller at the spot where it will stand and pull its trigger. For one that cannot point, click the
   spot on the canvas.

**Stop placing** leaves it. **Clear place**, under **More**, makes lumap forget where it stood; undo brings it
back. See [Point it at its place](../ambient/controller-lamps.md#point-it-at-its-place).

**If it goes wrong:**

- The button is greyed out: the controller is off, or a show is running.
- The camera did not see the light: turn the light bar toward the camera and press **Locate again**, or press
  **Place it**.
- The light stays blue: set DS4Windows' Lightbar Mode to Passthru, as below.
- Locating stops at once: no camera is set up, or it gives no picture. See [The camera](camera.md).

## Where controllers come from

| Controller | How it connects | What it can do |
| --- | --- | --- |
| **PlayStation controllers**: DualSense (PlayStation 5), DualShock 4 (PlayStation 4) | USB or Bluetooth, directly | Light, rumble, touchpad, motion and battery |
| **Xbox controllers** | Through **XInput**, the way Windows talks to Xbox controllers | Rumble and buttons. Windows has four places, so a fifth cannot be reached |
| Any controller through **DS4Windows** | As an Xbox one, and over DS4Windows' UDP server | What DS4Windows passes on |

A PlayStation controller is the same one in any order and on any port. Xbox controllers can change places when
they are switched on again: the card then asks "Is this still Shelf?", with **Yes** and a button that names the
other one.

<details>
<summary>How it works</summary>

A PlayStation controller is known by its address. A controller on a cable and on Bluetooth at the same time is
one card.

DS4Windows shows each PlayStation controller a second time as an Xbox one, and on its UDP server (port 26760) with
its touchpad, battery and address. **UDP** is a quick way for programs to send each other small messages. lumap
joins them, so one controller is one card. With the UDP server off nothing says that the two are the same, so
lumap joins them once the same three things were pressed on both. Switch the server on later and each controller
keeps its name, its seat and its part.

lumap keeps room for 16 PlayStation controllers. How many a computer's Bluetooth keeps up with has not been
measured.

Roles are kept with the show (`[[game.controller_roles]]`), lamps' places and settings beside them
(`[[game.lamps]]`), and both undo like any edit. A show made before there were several lamps opens with its one
lamp where it stood.

A game of your own sets the light bar and the rumble over OSC, such as `/game/rumble`. See
[The game kit](../developers/game-kit.md).

</details>

### Setting up DS4Windows

- **Light bar colours.** Set your profile's Lightbar Mode to **Passthru**, so DS4Windows leaves the light alone.
  Otherwise it paints the light bar blue again after lumap changes it.
- **Touchpad.** Switch on the UDP Server in DS4Windows' settings (`127.0.0.1:26760`) to steer the built-in game
  with the touchpad.
- **Ports.** Leave DS4Windows' own OSC server and sender off, or move them away from ports 9000 and 9001, so lumap
  can use those.

## Point at a wall

A DualSense or a DualShock 4 feels how you turn it, so you can point at the wall with it. No camera is needed.

### Paint with a controller

1. In Design, open the [Library](../design/library.md) and choose **Paint with a controller**. It is greyed out until
   such a controller is on.
2. Lay the controller still on a table for two seconds, until its settings say "Calibrated".
3. Hold a trigger (`L2` or `R2`) and point at the wall to draw. Let go to rest.
4. If the drawing sits beside where you point, point at the middle of the wall and click the stick.

**Degrees across wall** sets how far you turn the controller to cross the whole wall, from 10 to 90. **Brush** has
four kinds: "Neon", "Ink", "Sparkle" and "Rainbow".

### Move things between walls

In Ambient, switch on **Grab & move in the room** to carry screens and ambient pieces from one wall to another. It
needs at least one mapped wall, and pauses during a show and during a wall game.

| Way | How |
| --- | --- |
| **Hand pinch** | Hold a pinched hand over the piece, move it to another wall, open your fingers |
| **Controller gyro pointer** | Aim, hold `L2` or `R2` to grab, let go on the other wall |
| **Controller stick / buttons** | `L1` or `R1` picks a piece, the stick or the D-pad hops between walls, Cross or A drops it, Circle or B cancels. Works with any controller |

A game of your own gets where each player points on `/lumap/stage/pointer/<n>`: see
[The game kit](../developers/game-kit.md).

## What only a real controller shows

This list is for the people who make lumap.

<details>
<summary>Checks to do with real controllers</summary>

These were built against made-up pads and recorded packets:

- Three or more controllers at once, some as lamps: each with its own card, light, rumble and triggers, and each
  lamp found by the camera by its own light.
- How many PlayStation controllers one Bluetooth adapter keeps up with.
- A controller on a cable and on Bluetooth at once, and one that DS4Windows shows as well, each being one card.
- A DualSense's light bar over USB and over Bluetooth.
- Moving between workspaces without the controller helper restarting. It is kept two minutes after nothing needs it.

</details>
