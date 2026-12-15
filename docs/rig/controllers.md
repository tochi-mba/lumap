---
updated: 2026-12-15
related: [../interactive/game-mode.md, ../ambient/room-lamp.md]
---
# Controllers

Connect game controllers, give each one a job, and find them in the room.

The controller card (in the Interactive workspace, and wherever the Game card shows) lists every
controller lumap sees under **Controllers and roles**, one small card each: its name and
battery, a role menu, an *Identify* button, and its two sticks inside the deadzone ring with
both trigger fills.

A game of your own sets the light bar and rumble over OSC; see
[The Complete Game Kit](../developers/game-kit.md) for the engine side.

## Where controllers come from

- **DS4Windows** shows each pad twice: as an Xbox (XInput) controller, which carries the
  buttons, sticks and rumble, and on its UDP server (port 26760), which adds the touchpad, the
  battery and the pad's MAC address. lumap joins the two by slot number, so one pad is one card.
- **Xbox controllers** (XInput) appear on their own, without touchpad or battery.
- A pad keeps its id while it is plugged in, out and in again: its MAC address once DS4Windows
  has reported it, otherwise its XInput slot (`slot:0`..`slot:3`).
- Hints under the cards say when something is missing: no controller at all, a pad that
  reaches lumap over UDP only (it cannot rumble until DS4Windows' Xbox 360 output is on), or no
  UDP server (no touchpad or battery).

### Setting up DS4Windows

- **Light bar colours.** Set your DS4Windows profile's Lightbar Mode to Passthru. Otherwise
  DS4Windows paints the light bar blue again after lumap changes it.
- **Touchpad.** Switch on the UDP Server in DS4Windows' settings (`127.0.0.1:26760`) to steer the
  built-in game with the touchpad.
- **Ports.** Leave DS4Windows' own OSC server and sender off, or move them away from ports 9000 and
  9001, so lumap can use those.

## Roles

| Role | What it does |
| --- | --- |
| Player 1 | Plays the built-in game; game rumble (`/game/rumble`) goes to it. |
| Player 2..4 | Seats for external games. |
| Room lamp | Its triggers pulse the room effects, it holds the light bar and the Light Bridge, it is the controller to locate, and a Tesla arc that strikes the controller buzzes it. |
| Show remote | Its buttons fire the controller rules (Automations). |
| Off | Ignored. |

A controller with no role chosen takes the first free player seat. With no Room lamp pad the
room follows Player 1, and with no Show remote the rules follow Player 1, so one controller on
its own does everything, exactly as before. Roles are kept with the show
(`[[game.controller_roles]]`) and undo like any edit; choosing a seat another pad holds takes it
from that pad.

*Identify* buzzes that controller (even with Vibration off, never in a blackout) and flashes
the light bar.

## Haptic clip studio

A clip is a rumble shaped over time: keyframes for the heavy (left) and light (right) motor,
each reached by a step, a ramp or a smooth ease, gated by a pulse rate with its own duty
cycle. Pick a preset (Tap, Heartbeat, Ramp up, Fade out, Engine, Sweep left to right,
Thunder), set the pulse rate and duty, watch both curves, and *Play clip* on Player 1 at the
Vibration strength. Games and OSC play a preset, or a clip saved with the show, with
`/game/rumble clip:<name>`, for example `clip:heartbeat`. Case does not matter, and a saved clip
wins over a preset of the same name.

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

## Locate controller

**What it is.** lumap finds a DualShock controller in the room by its light: the lightbar goes
dark, then white, for about a second while the camera watches. Games and the Light Bridge use
where it sits. See [Several controllers, roles and haptic clips](#controllers).

**Where.** *Locate controller* on the camera card, the scan results, the controller card and the
Light Bridge, with a pill saying *Located*, *Not located yet* or *Controller off*, and *Cancel
locate* while it runs. *Also locate controller light* on the camera card and in *Quick Scan* does
it right after a scan.

**What can go wrong.** The button is greyed out until the controller is on. *Could not spot
controller lightbar* means the camera did not see the light: turn the lightbar toward the camera,
and if DS4Windows keeps it locked blue, set its Lightbar Mode to Passthru. It also stops when no
camera is set up or the camera gives no picture.

## What only a real controller shows

These were built against fake pads and recorded packets; check them on the rig:

- Two pads in DS4Windows at once, each with its own card, rumble and triggers.
- Rumble on two pads at the same time (each XInput slot has its own motors).
- A DualSense's light bar over USB and over Bluetooth (lumap builds the report; DS4Windows
  still gives it rumble and buttons).
- Moving between steps without the controller helper restarting (it is kept two minutes after
  nothing needs it).
