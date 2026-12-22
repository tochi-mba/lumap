---
updated: 2026-12-15
related: [../rig/scan.md, ../perform/go-live.md]
---
# Wall Sim

See the show on a picture of your room, with no projector plugged in.

**Wall Sim** above the canvas (or `Ctrl+Shift+M`) opens *Simulated Wall*: a small window over the
editor showing the show on the photo of your scanned room, so you can rehearse with no projector
plugged in. When a scanned show is open and a projector's display is missing, a *Projector
unplugged* bar above the canvas offers *Open Practice wall* (or *Dismiss*).

In the window (Practice wall): *Simulated* (the room photo with the projection on it), *As sent* (only what the
projector sends, on black) and *Side by side* (bare wall on one side, projection on the other: drag to
move the divider). *Dark* to *Light* sets the room light, *Scan* uses the light measured in the
scan. The view picker follows the canvas, or shows *All Projectors (Main Camera)*, an audience
seat or one projector. *Blur and shadows* and *Controller glow* switch those effects; *Room and light*
has the rest. *Pop out* makes it a window of its own, *Dock* puts it back, *Min* folds it,
*Close* closes it. While the wall is held it says *HELD*.

Wall Sim stays available in show mode, from the lock bar.

## The room's light

How a picture looks depends on how dark the room is. Drag *Dark* to *Light* (*Room light level*), or
right-click the picture for a ready-made one:

| Choice | Use it for |
|---|---|
| *Midnight (0%)* | A room with no light on |
| *Dim Lamp (25%)* | One lamp in the corner |
| *Daylight (80%)* | Curtains open. Most pictures wash out, which is worth knowing first. |
| *Measured Scan Light* | The light your room had when you scanned it |

## Options

- *Same as the canvas*, in the view picker, always shows what you are working on.
- *Flip wipe axis* turns the divider of *Side by side* on its side. In another view, **Switch to
  Side by side** stands under it.
- *Respect Hold the wall* shows the held picture here too while the wall is held, and not your newest
  changes.
- *Always on Top (Detached)* keeps the popped-out window above other windows.
- *Lock Aspect Ratio* keeps the window the shape of the picture. Hold `Shift` while you resize to be
  free of it.

## Try a controller without one

Right-click a place in the picture and choose *Pin virtual controller here*. Effects that use a
controller's place, such as the [Light Bridge](../ambient/room-lamp.md#light-bridge), then act as if
one stood there. *Clear controller pin* takes it away; with several lamps it reads *Clear every lamp's
place*.
