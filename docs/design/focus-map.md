---
updated: 2026-12-22
related: [clocks.md, ../rig/scan.md]
---
# Focus map and room realism

See where the picture is sharp enough for text before you put any there.

**See the focus & room realism** before you go live. A projector is sharp at one distance. A box
close to the lens, or a lamp well in front of the wall, gets a softer picture than the wall. The scan
measures how soft.

## See where it is sharp

**Before you start:** a [scan](../rig/scan.md) of the projector.

1. Open Design, and choose *Projector* under *View*.
2. Open *Overlays* above the canvas and tick *Focus map*.
3. Point at a place to read its blur, such as "12 px blur: soft: no fine text".

**You should see:** colours over the canvas, with a key in the corner:

| Colour | Blur in projector pixels | What reads there |
|---|---|---|
| Clear | Under about 5 | Everything |
| Yellow-green | About 5 to 24 | No fine text or thin lines |
| Orange-red | Over about 24 | Broad looks only: colour, light, big shapes |
| Grey | The scan read nothing | Unknown. It does not mean sharp. |

**If it goes wrong:**

- *Focus map* is grey: the scan has no sharpness in it. Scan the projector again.
- All of it is soft: turn the projector's focus ring, then scan again.

## Put text where it can be read

Words and clock figures need a surface that is in focus, flat and dark. lumap helps in three places:

- **The Library.** After a scan it says *Best for clock/text: \<surface>*. Click it to select that
  surface. It names one only when a line of text fits on a flat, clear part of it, large
  enough to read from across the room. It also warns when the surface you chose is out of focus.
- **The *Widget gallery*.** Every *Add* button is grey when the surface is smaller than 48 x 32
  projector pixels, or when the scan found it blurred. The reason stands there. With no
  scan only the size is checked.
- **The settings of a clock, a ticker or a widget.** *Where this text reads well* lists up to five
  places, best first. Point at one to see it in the picture. Click it to put the text there. One Undo
  puts it back.

Each place in that list is the largest upright rectangle on one thing: one of your own surfaces, a face
the scan found, or the bare wall. It keeps clear of edges, of what stands in front and of what the scan
could not read. Its name says why it is good, such as "On the door, upper half: sharp, bright, wide".

When no place is good enough, the list says why and what helps: scan the room, move what blocks the
light, focus the projector, or point it at a barer stretch of wall.

**Note:** a widget is light on black. Nothing is drawn behind it, so the wall round the text stays dark.

## See it as the room will show it

*Simulate room optics*, in *Overlays*, draws the canvas, the stage view and *Whole room* the way the
room really shows them: blurred where the scan found blur, dimmed where something blocks the beam, and
a little washed out by the room's own light. It is off until you turn it on. While it is on, a small
label on the canvas says so.

It is a preview only. The projectors always get the sharp picture.

## Where the light cannot reach

An **unreached shadow** is a part of the wall that a projector cannot light, because something stands
in the way. After a scan, *Unreached shadows* in *Overlays* shows them. *Show unreached shadows* in the
menu of a right-click on empty canvas does the same.

Keep words and faces off them, or light that place with a second projector.

## Focus, optics and room edges

The same layers have other names in the scan results sheet and in the command palette (`Ctrl+K`):

| In *Overlays* | In the scan results sheet | In the command palette |
|---|---|---|
| *Focus map* | *How sharp* | *Focus map* |
| *Simulate room optics* | | *How sharp it will look* |
| *Unreached shadows* | *Where no light reaches* | *Where no light reaches* |
| *Room edges* | *Edges and corners* | *Room edges* |

The sheet also has *How deep* and *What went wrong*, and *Grey by depth* when the room has more than one
depth: see [How a scan works](../rig/scan-details.md#relief-and-the-lens-bend).

Design's **Library** lists the room's edges too, with a switch that lights each one: see
[Light on the room's edges](room-effects.md#light-on-the-rooms-edges).
