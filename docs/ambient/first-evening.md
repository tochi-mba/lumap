---
updated: 2026-12-22
related: [atmospheres.md, room-switch.md, after-a-restart.md]
---
# Make the room look good when nothing is on

In about five minutes you will have a clock, a slow picture and a sound on your wall, and they will
come by themselves whenever no show is running.

lumap calls this the **ambient scene**. It is separate from your show: a show takes the wall, and the
scene comes back after it.

**Before you start:**

- A projector that is on, with its window open on it. See
  [Projectors and displays](../rig/projectors.md).
- At least one mapped wall or object. [A scan](../rig/scan.md) finds them for you. With none, a first
  atmosphere puts one plain surface over the whole picture, which is enough to try it.

## Put something on the wall

1. Open the **Ambient** workspace.
2. Under **Atmosphere** in the left panel, press *Calm night* or *Warm room*. Each is a whole scene:
   a slow picture, a clock, a lamp and a sound.
3. Look at the wall. If it is too bright, open **Timing, style & daylight** and lower
   *Scene brightness*.
4. If you do not want the sound, press `M`. Press it again to bring it back.

You should see the scene fade in, and the switch at the top of the panel read *On Now*. Undo
(`Ctrl+Z`) brings back what was there before.

## Say when it comes on

1. On the switch at the top of the panel, press *Auto Between Shows*.
2. Under **Timing, style & daylight**, set *Comes back after* to how long the room must be quiet
   first. It starts at 20 seconds.
3. Press **Go live**. *Auto Between Shows* works only while you are live.

You should see the scene come up at once. From now on GO takes it away, and it comes back when the
show is over.

## Make it calm at night

1. Under **Room behaviors**, open **Evening wind-down** and tick it. The wall turns warm and dim now.
2. To have that happen by the clock instead, untick it, open *Wind-down schedule* and tick
   *Follow evening schedule*. It starts at 21 and ends at 7 until you change it.

**Quiet hours** are already on, from 23:00 to 7:00: nothing bright or loud comes up by itself then.
See [Quiet hours](room-switch.md#quiet-hours).

## If it goes wrong

- *On Now* is grey: the scene has nothing to show. Press **Add a clock** under the switch, or pick an
  atmosphere.
- The wall stays dark: read the line under the switch. It says why, for example that nothing is set for
  this hour.
- The scene never comes by itself: check that you are live, that the switch says *Auto Between Shows*
  and that no show is waiting on its last cue.
- Nothing at all on the wall: see
  [Nothing on the wall](../reference/troubleshooting.md#nothing-on-the-wall).

## Where to go next

- [Atmospheres](atmospheres.md): what each of the nine does.
- [Pieces and the room canvas](pieces.md): choose what goes on which wall.
- [Parts of the day](day-parts.md): one thing in the morning, another at night.
- [Three automations to start with](automation-recipes.md): the doorbell, sunset and coming home.
- [Keep the room running](after-a-restart.md): have it come back when the computer restarts.
