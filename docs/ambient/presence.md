---
updated: 2026-12-22
related: [room-switch.md, automations.md, ../rig/camera.md]
---
# Presence and the manual override

The room notices when somebody is there, and you can overrule it.

**Presence** dims the ambient scene in an empty room and brings it back when you walk in, like a light with a
motion sensor. It never fights a person: when you change the room by hand, it waits.

## Presence

**Before you start:** you need an [ambient scene](room-switch.md) and a [camera](../rig/camera.md) that sees the
room. Presence uses the camera you already have. It looks for movement, and nothing leaves this computer.

1. In the **Ambient** workspace, under **Room behaviors**, turn on *Wake on camera motion*.
2. On the room's switch, choose *Auto Between Shows*. *On Now* and *Off* are choices by hand, and presence
   does not change those.
3. Walk through the room. The badge beside *Wake on camera motion* should read *Presence: Active*, and
   **I see someone** comes up.
4. If it misses you, pick **More sensitive**. If it wakes for nothing, pick the less sensitive choice beside it.

### What the badge says

| Badge | What it means | What the wall does |
|---|---|---|
| *Presence: Active* | Somebody is there | As bright as you set it |
| *Presence: Greeting* | Somebody just walked in | Straight to full, and then it settles |
| *Presence: Resting* | Nobody has moved for 3 minutes | Only the clocks stay, dim. With no clock, everything stays as a dim glow. Sounds stop |
| *Presence: Dark* | Nobody for 15 minutes | The pieces are off, but for a faint glow so that the camera can still see |
| *Presence: Cannot see* | The camera's picture is too dark to tell | It stays as it was |
| *Presence: Manual only* | There is no camera picture | As bright as you set it. You run the room by hand |
| *Presence: Active (held)*, *Presence: Resting (held)*, *Presence: Dark (held)* | The pictures stopped after presence had some | It stays as it was. After 30 seconds without pictures the scene is on as you set it |

While the camera cannot tell, a line on the card says when somebody was last seen and why: *Last seen 4 min ago.
The camera's picture has stopped.* "Cannot see" is never counted as "nobody is here".

A camera with **Night vision** (infrared) can still see movement in a pitch-black room instead of
falling back to *Presence: Cannot see*, which also lets the bedside Path light turn on when
*Movement wakes the room at night* is on.

Presence goes by movement, not by people. A television, a swaying curtain or a pet in the camera's view counts as
somebody, even on the less sensitive setting. Point the camera away from them.

A hand the camera follows, a controller in use, a touch on the phone remote, and a real pointer move or key press inside lumap's window count as somebody too. While a pointer or key event at the controls is why the room is lit, the card reads **Somebody at the controls** and eases the room to the level the hour calls for (at night, the night level). Programs such as OSC, MIDI, and rules never wake a dimmed room.

*Presence fine tuning* has the times and levels: *Rest after quiet*, *Dark after quiet*, *Resting brightness*,
*Greeting pulse* and more.

### When the camera drops out

A gap in the camera's pictures is never somebody coming or going.

- **At first:** the room stays as it was, and both the quiet time and night-mode stillness timer stand still. The card reads *Waiting for the camera to come back. The room stays as it is.* (Hover the pill to see how long the gap has lasted.)
- **After 30 seconds:** the scene is drawn as bright as you set it, so that a lost camera never leaves you in
  the dark.
- **After a minute:** the card adds *Still no picture. Check the camera's cable or Wi-Fi.* with a **Camera** button to open the **Camera** card in Rig.
- **When the pictures come back:** lumap waits three seconds before it reads them (including for zone-only set-ups with presence turned off), because a camera that is finding its exposure shows movement nobody made. After a long gap into an empty dark room, the scene fades down smoothly over the normal fade time rather than dropping in a single frame.

*Presence: Manual only* is kept for when there is genuinely no camera. A scan or a position check borrows the camera. Presence waits, and goes on from where it was.

### Empty-room rules

A rule can wait for *Room empty* for some minutes, or for *Someone comes in*. A rule for *Room empty 60 min* runs
once, an hour after the last person left, and again only after somebody has come and gone. See [Automations](automations.md#triggers).

### When somebody stands in front of the projector

Presence never turns the projector's light off a person. A second camera can: see
[When somebody stands in the beam](../rig/beam-dimming.md).

## The manual override

When you change the room yourself, your change wins for a while. That is a **manual override**. It starts when
you press *On Now* or *Off*, move the scene's brightness, choose an atmosphere, or change a piece from a
controller or the phone. It happens only if something automatic is watching: presence, a piece with hours, or a
rule that changes the scene.

You should see *Manual override active* under the switch, with *Yours until Evening* or whichever part
of the day comes next. Choose how it ends:

| Choice | It ends |
|---|---|
| *Until Evening* (or the next part of the day) | When the scene next changes. If that is under 30 minutes away, it waits for the one after |
| *For 2 hours* | After two hours |
| *Until I say* | When you press **Resume Auto** |

All three also end when presence has seen an empty room for 10 minutes. *Override ends after empty*, in
*Presence fine tuning*, sets how long, and 0 turns that off.

**Resume Auto** ends it at once. It puts the brightness back and sets the switch to *Auto Between Shows*.

While it holds, presence does not dim the room and rules may not change the scene. If you only moved the
brightness, the day goes on: at dusk the evening's pieces still come. It lasts through a restart of lumap,
unless its time ran out meanwhile.

## If it goes wrong

- **The badge says Manual only:** no camera picture. Pick a camera in **Rig**, or see
  ["Starting the camera" never ends](../reference/troubleshooting.md#starting-the-camera-never-ends).
- **The badge says Cannot see:** the room is too dark for the camera. Leave a small light on, raise
  *Resting brightness*, or use a camera with **Night vision**.
- **The room goes dim while you sit still:** make *Rest after quiet* longer, or pick **More sensitive**.
- **The room does nothing by itself:** look for *Manual override active*, and press **Resume Auto**.

## Addresses

| Address | Value |
|---|---|
| `/ambient/presence/enabled` | on or off |
| `/ambient/presence/motion_threshold`, `stay_threshold` | 0 to 0.5: the movement that wakes the room, and that keeps it awake |
| `/ambient/presence/wake_secs` | seconds of movement before it wakes |
| `/ambient/presence/rest_after_secs`, `dark_after_secs` | seconds of quiet |
| `/ambient/presence/rest_level` | resting brightness, 0.05 to 0.9 |
| `/ambient/presence/fade_secs`, `greet_secs` | seconds |
| `/ambient/presence/override_expiry_secs` | seconds of empty room; 0 never |
| `/ambient/resume` | Resume Auto (a 0 is ignored) |
| `/ambient/override` | 1 takes the room over, 0 gives it back |

lumap sends `/ambient/presence/state` (`active`, `greeting`, `resting`, `dark`) when it changes, and
`/ambient/override` (1 or 0) when the override starts or ends.

## Related

- [The ambient scene](room-switch.md)
- [Wake the room when someone walks in](automation-recipes.md#wake-the-room-when-someone-walks-in)
