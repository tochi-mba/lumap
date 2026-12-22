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
them all, and *Ledge to walk* picks one (*Choose a ledge* until you do). Without a scan the button is greyed out, with
**Scan this projector** under it; without a ledge it says *The scan found no ledge under the surface
Mote is on.* Addresses: `/source/<id>/pose`, `mood` (by name), `position`, `scale`, `patrol`.

*Mote follows the room's mood* lets the room set its pose and mood. Mote greets whoever comes in,
sits up while they are here, and curls up when the room is empty or the companion is hushed. The
hour and the music count too. To see who is there it needs a camera and *Wake on camera motion* on
the Ambient card (see [Presence](../ambient/presence.md)); without them only the hour and the music
move it. The camera then watches while Mote is on the wall; the switch alone never turns it on, and
*Turn the camera off* still turns it off. The line under the switch says who sets Mote now. Pick a
pose or a mood yourself, or let a rule or OSC set one, and yours stays until you turn the switch on
again. While a show runs, Mote does what the show says. The switch starts off, and goes off again
when the show is closed.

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

A glass dome drawn on the wall around a mapped object on a table or shelf, filled with snow, gold
dust, petals or ash. Add it from the *Creatures & 3D* tiles in *Design > Library* (it targets the
selected surface without replacing what that surface shows).

- **How it looks:** a thin bright glass rim, two long soft reflections that drift, and a warm
  wooden foot where it meets the ledge. To avoid shiny-table glare, the wooden foot is drawn only
  on the wall side of the ledge unless *Matte surface* is on. Flakes behind the object are hidden
  by it, flakes in front light up as they cross it, and the rest settle and drift along the
  object's real top edge and on the ledge inside the ring.
- **Settings:** *Object* (the mapped surface; works with a mapped outline alone when no 3D scan
  exists), *Dome size* (`1.2` to `2.5` times the object, default `1.6`), *What falls* (*By the hour*
  for petals in the morning, gold dust at sunset and snow at night, or *Snow*, *Gold*, *Petals*
  or *Ash*), *Shake with controller* (default on) and *Matte surface* (default off).
- **Shaking and stirring:** shaking a motion-capable controller throws all settled particles back
  into swirl within a tenth of a second. It also stirs gently on musical bars and every few
  minutes on its own. Without a controller, use *Shake dome*, an automation rule setting
  `/source/<id>/shake`, or a hand passing through the dome. Addresses:
  `/source/<id>/dome_scale`, `falls`, `shake_with_controller`, `matte_surface`, `shake`.
