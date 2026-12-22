---
updated: 2026-12-22
related: [library.md, ../interactive/audience-view.md]
---
# Mote and 3D illusions

A small creature that walks the wall, and objects that look solid.

## Mote, the pet

A small creature drawn live, walking a path on its surface. Add it with the *Mote Pet* tile or
*+ Add* > *Mote Pet*. Settings: *Pose* (*Idle*, *Walk*, *Sit*, *Leap*, *Sleep*, *Greet*), *Mood*
(*Calm*, *Playful*, *Curious*, *Sleepy*; it also sets how briskly it walks), *Path* (where it
stands along its path), *Scale*, *Pet colour*, *Path waypoints* (*+ Waypoint*, *Reset path*, an x
and y per point, and a button that says *Remove waypoint* for each; with none it walks a flat ledge near the bottom), and *Patrol speed* (in the
*Walk* pose it walks the path and back by itself; 0 walks on the spot). After a scan, *Snap path
to scanned ledge* puts its path on the longest ledge under its surface, *Roam every ledge* walks
them all, and *Ledge to walk* picks one (*Choose a ledge* until you do). Without a scan or a ledge the button is greyed out and
says why (*Scan this projector in Rig first, ...*, *The scan found no ledge under the surface
Mote is on.*). Addresses: `/source/<id>/pose`, `mood` (by name), `position`, `scale`, `patrol`.

## 3D illusions

An object drawn so it looks solid from one seat: *3D Globe* (a turning banded sphere),
*Recessed Box Hole* (a hole into the wall) and *Floating 3D Sprite* (a glowing billboard). Add one
from the *Creatures & 3D* tiles or *+ Add* > *3D Illusion*. Settings: *3D Shape*, *Viewpoint*,
*Radius*, *Anchor X*, *Anchor Y*, *Depth* (under 1 it floats in front of the wall, over 1 it sits
behind it; for the box hole, how deep the hole goes), *Spin speed* and *Illusion colour*.
Addresses: `/source/<id>/radius`, `spin_speed`, `position/x`, `position/y`, `position/depth`.

A viewpoint is a seat: in the scan's *Walk around the room (one camera)*, tick *I watch from
here* on a photo spot. With no viewpoint (*(none)*), or one without four usable points, the
object is drawn with no warp for any seat, so the 3D effect does not hold.

## Dome over Your Mug

A snow globe drawn on the wall round a real object on a table or shelf, with snow, gold dust,
petals or ash in it. Add it from the *Creatures & 3D* tiles in *Design > Library* (it targets the
selected surface without replacing what that surface shows).

- **How it looks:** a rounded glass dome that catches the light on its rim and in a small window
  of reflection, on a low wooden foot. Near flakes are larger, softer and faster than far ones.
  Those behind the object are hidden by it. What comes down lies as a soft drift on the object's
  own top edge and on the floor of the dome. Everywhere outside the dome the wall stays black.
- **Settings:** *Object* (the mapped surface it stands over; a mapped outline is enough, no scan
  is needed), *Dome size* (`1.2` to `2.5` times as wide as the object, default `1.6`), *What falls*
  (*By the hour* for petals in the morning, gold dust at sunset and snow at night, or *Snow*,
  *Gold*, *Petals* or *Ash*), *Shake with controller* (default on) and *Matte surface* (default
  off: no light falls on the table, which may shine; on, the wooden foot comes down in front of
  the ledge). When what falls changes, the flakes turn one by one.
- **Shaking it:** shake a controller that feels motion, press *Shake dome*, pass a hand through
  the dome, or let an automation rule set `/source/<id>/shake`. The snow flies up at once and is
  down again in about 20 seconds. *Shake dome* is not an edit, so there is nothing to undo. The
  dome also sways on the bars of the music, and stirs by itself every minute or two.
- **Calm:** during the evening wind-down, or with *Reduced motion* on in the wall menu's
  settings, a shake lifts the snow only a little and the dome does not stir by itself.
- **When the object is gone:** a dome whose object was deleted draws nothing. Select the dome:
  its card says so, and *Object* takes another one, also on another projector.
- **How bright:** the whole dome gives at most about a tenth of the light of a white wall, however
  large its object is. Only the running app draws it: in a picture from `lumap render` its place is
  black.

Addresses: `/source/<id>/dome_scale`, `falls`, `shake_with_controller`, `matte_surface`, `object`,
`shake`.
