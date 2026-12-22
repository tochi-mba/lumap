---
updated: 2026-12-22
related: [controllers.md, ../interactive/game-mode.md, ../developers/game-kit.md]
---
# Sticks and rumble

Stop a worn stick from drifting, set how far a stick must move, and make rumble clips.

**Before you start:** a [controller](controllers.md) that is on. The controls are on the controller card, in the Interactive
workspace. With several controllers on, or none, the picture of the controller is folded away: press
**Show controller diagram**.

## Centre sticks: a worn stick that never comes back to the middle

A worn stick rests a little off the middle, so it nudges the paddle by itself. The card then says so, such as
*Left stick drifts (rests at +0.15)*.

1. Put the controller down and let go of it.
2. Press **Centre sticks**. It takes about a second.

**You should see:** the stick in the middle of its picture.

**If it goes wrong:** lumap refuses while a stick is pushed or a button or trigger is held. Let go of everything and press it
again.

<details>
<summary>How it works</summary>

lumap reads where each stick rests and takes that off every reading from then on, before the deadzone, stretched so that a full push
still reaches the end both ways. The rest is kept per controller (by its id) in this computer's settings file, not in the show. The card
speaks up when a stick holds one value off the middle for five seconds with nothing pressed. Centring refuses while a stick is pushed
past a third of its travel.

</details>

## The deadzone

**Stick deadzone** sets how far a stick must move before lumap takes it for a push. It starts at 15 %. Turn it up when a stick is
restless, and down when the game answers late.

The card shows the sticks as games read them, with the raw left stick small and grey beside them. A stick lights up only once it leaves
the deadzone ring. Over OSC the setting is `/game/deadzone`.

## Haptic clip studio

A clip is a rumble shaped over time.

1. Pick a preset: Tap, Heartbeat, Ramp up, Fade out, Engine, Sweep left to right or Thunder.
2. In the **Clip waveform**, drag the points. Double-click to add one. Each point, a **keyframe**, says how strong the rumble is at that
   moment, for the heavy (left) and the light (right) motor.
3. Choose how lumap fills in between the points in **Keyframe ease**.
4. Set **Clip pulse rate** (how many pulses a second) and **Clip duty** (how much of each pulse is on). The **duty** is that share.
5. Press **Play clip**. Player 1's controller plays it, at the strength set for the vibration.
6. To keep it, type a name, such as "Door slam", and press **Save clip with the show**. A clip of that name is replaced.

You should feel the clip in your hand.

Games and OSC play a preset or a saved clip with `/game/rumble clip:<name>`, such as `clip:heartbeat`. Case does not matter, and a saved
clip wins over a preset of the same name.
