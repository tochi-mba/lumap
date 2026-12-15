---
updated: 2026-12-15
related: [controllers.md, ../interactive/game-mode.md, ../developers/game-kit.md]
---
# Sticks and rumble

Stop a worn stick from drifting, set how far a stick must move, and make rumble clips.

The controls are on the controller card, in the Interactive workspace.

## Haptic clip studio

A clip is a rumble shaped over time. You set **keyframes** for the heavy (left) and the light (right)
motor: points where you say how strong the rumble is at that moment. lumap fills in between, with a
step, a ramp or a smooth ease (*Keyframe ease*). Drag the points in the *Clip waveform*, or double-click there to add one. The rumble can also pulse: the pulse rate says how often, and the
**duty** how much of each pulse is on rather than off. Pick a preset (Tap, Heartbeat, Ramp up, Fade out, Engine, Sweep left to right,
Thunder), set the pulse rate and duty, watch both curves, and *Play clip* on Player 1 at the
Vibration strength. Games and OSC play a preset, or a clip saved with the show, with
`/game/rumble clip:<name>`, for example `clip:heartbeat`. Case does not matter, and a saved clip
wins over a preset of the same name.

The sliders are *Clip pulse rate* (how many pulses a second) and *Clip duty* (how much of each is on).
To keep a clip, give it a name, such as "Door slam", and press *Save clip with the show*. A clip of
that name is replaced.

## The deadzone

Sticks reach lumap raw; the one *Stick deadzone* (`/game/deadzone`, default 15 %) is applied
where they are read. Earlier versions also cut a fixed 15 % first, so a stick now answers a
little sooner off centre.

With several controllers on, or none, the picture of the controller is folded away: *Show controller
diagram* opens it.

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
