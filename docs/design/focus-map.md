---
updated: 2026-12-22
related: [clocks.md, ../rig/scan.md]
---
# Focus map and room realism

See where the picture is sharp enough for text before you put any there.

**See the focus & room realism** (the canvas toolbar). A projector is sharp at one distance:
a box close to the lens, or a lamp well in front of the wall, gets a softer picture than the
wall, and the scan measures how soft. *Focus map* lays that over the canvas: clear where the
picture is sharp, tinted in signal where it is soft (no fine text or thin lines), in the live
colour where it is blurred (broad looks only: colour, light, big shapes), and grey where the
scan read nothing (unknown, not sharp). A key in the corner gives the bands in projector
pixels of blur (sharp under about 5 px, soft to about 24, blurred beyond), and the pointer
reads the blur under it ("12 px blur: soft: no fine text"). *How sharp it will look* (in
*Overlays*, off until you turn it on) draws the canvas, stage view, and *Whole room* view the
way the room really shows them: blurred by the scan's focus, dimmed where objects cast shadows
or block the beam, and lifted slightly by room light washout so you see shadows and readability
gaps before going live. While it is on, a pill on the canvas says so. It is a preview only: the
projectors themselves always stay sharp, and toggling it off shows the clean unshaded scene.

## Put text where it can be read

Words and clock figures need a surface that is in focus, flat and dark.

- After a scan, the Library says *Best for clock/text: \<surface>* (click it to select that
  surface; hover for why). It names a surface only when a line of text fits on a flat, clear part
  of it at a height you can read from across the room. It also warns in the live colour when a target surface is out of focus or read badly; hover for why.
- The *Widget gallery* checks the surface first. A surface smaller than 48 x 32 projector pixels,
  or one the scan found blurred, greys out every *Add* button with the reason, for example
  *... is too blurry for small text: pick a sharper surface, or refocus the projector and scan
  again.* With no scan only the size is checked.
- The settings of a clock, a ticker or a widget list up to five places under *Where this text
  reads well*, best first. Each is the largest upright rectangle that lies wholly on one thing: one
  of your own surfaces first, then a face the scan found, then the bare wall. It keeps clear of
  every edge, of what stands in front and of what the scan could not read. A place is named after
  its thing and says why it is good, such as "On the door, upper half: sharp, bright, wide". Point
  at one to see it in the picture, and click it to put the text there, in front of what is there.
  One Undo puts it back.
- When no place is good enough, that list says why and what helps: scan the room, move what blocks
  the light, focus the projector, or point it at a barer stretch of wall.
- A widget is light on black: nothing is drawn behind it, so where it is clear the wall stays
  dark.

## Where the light cannot reach

An **unreached shadow** is a part of the wall that a projector cannot light, because something stands
in the way. *Unreached shadows* in Design's *Overlays* menu shows them after a scan (*Show unreached shadows*
when you right-click the canvas). Keep words and
faces off them, or light that place with a second projector.

## Focus, optics and room edges

*Focus map*, *How sharp it will look*, *Where no light reaches* and *Edges and corners* are in Design's
*Overlays* menu and are described above. The scan
results sheet has the same layers as toggles (*How deep*, *How sharp*, *Where no light reaches*,
*What went wrong*, *Edges and corners*), and *Grey by depth* when the room has more than one depth:
every reading's depth by the room's own rule (see [How a scan works](../rig/scan-details.md#relief-and-the-lens-bend)). Design's **Library** lists the edges too, with a switch that lights
each one; see [Light on the room's edges](room-effects.md#light-on-the-rooms-edges).
