---
updated: 2026-12-22
related: [top-bar.md, ../rig/scan.md, ../perform/go-live.md]
---
# Wall Sim

See the show on a picture of your room, with no projector plugged in.

Press **Practice wall** above the canvas, or `Ctrl+Shift+M`. A small window named *Simulated Wall*
opens over the editor and shows your show on the photo of your scanned room. Without a
scan it shows it on a plain wall. You can rehearse with no projector at all.

You can also open it from the output pill at the top, from the bar at the top of a live
show, and from the *Projector unplugged* bar, which comes up when a scanned show is open and a projector's
display is missing (*Open Practice wall*, or *Dismiss*).

Drag the title to move the window and its corner to resize it. *Min* folds it and *Expand* opens it
again. *Pop out* makes it a window of its own, *Dock* puts it back, and *Close* closes it.

## Three ways to look

| Choice | What you see |
|---|---|
| *Simulated* | The photo of the room with the show on it |
| *As sent* | Only what the projector sends, on black |
| *Side by side* | The bare wall on one side, the show on the other. Drag the divider to compare |

The list under them (screen readers call it *Practice wall view*) says which wall you look at.
*Same as the canvas* always shows what you are working on, and you can also pick one projector. With
a scan it also offers *All Projectors (Main Camera)* and the seats of your audience.

Scroll to come closer, up to eight times. Drag with the middle mouse button to move about, and
double-click to see the whole wall again.

## The room's light

How a picture looks depends on how dark the room is. Drag the slider from *Dark* to *Light*, or press
*Scan* for the light your room had when you scanned it. *Room and light* has ready-made ones:

| Choice | Use it for |
|---|---|
| *Midnight (0%)* | A room with no light on |
| *Dim Lamp (25%)* | One lamp in the corner |
| *Daylight (80%)* | Curtains open. Most pictures wash out, which is worth knowing first |
| *Measured Scan Light* | The light your room had when you scanned it |

*Blur and shadows* adds what a real projector does: a soft edge where it is out of focus, and shadows
behind things. *Controller glow* shows the coloured light of a game controller in the room.

## Try what answers people

Some effects answer to a person or a hand on the wall. Try them with no camera: press `Sim: Off` to
step to `Sim: Shadow` and then to `Sim: Spot`, and drag in the picture.

- `Sim: Shadow` casts a shadow, as if somebody stood there. *Height* and *Distance* say how tall they
  are and how far from the wall.
- `Sim: Spot` shines a bright spot, as if somebody pointed a light.

This does not work in *Side by side*. *Switch to Simulated* takes you to a view where it does. A
built-in game can be played here with the mouse too: it is the real game, so what you do shows on
the wall when a projector window is open.

## Try a controller without one

Right-click a place in the picture and choose *Pin virtual controller here*. Effects that use a
controller's place, such as the [Light Bridge](../ambient/room-lamp.md#light-bridge), then act as if
one stood there. When the show has lamps, the menu names each of them instead, so you can put it where
it stands. *Clear controller pin* takes it away again; when more than one lamp has a place it reads
*Clear every lamp's place*.

## Options

*Room and light* also has these, and so does a right-click on the picture:

- *Flip wipe axis* turns the divider of *Side by side* on its side.
- *Respect Hold the wall* shows the held picture here too while the wall is held, not your newest
  changes. The window says *HELD* for as long as the wall is held.
- *Always on Top (Detached)* keeps the popped-out window above other windows.
- *Lock Aspect Ratio* keeps the window the shape of the picture. Hold `Shift` while you resize to be
  free of it.
- *Reset zoom* shows the whole wall again.
