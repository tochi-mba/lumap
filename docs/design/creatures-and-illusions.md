---
updated: 2026-12-22
related: [library.md, ../interactive/audience-view.md]
---
# Mote and 3D illusions

A small creature that walks the wall, and objects that look solid.

## Mote, the pet

A small creature that lives on your wall. Add it with the *Mote Pet* tile or *+ Add* > *Mote Pet*.
It walks its path, stops, looks round, sits, naps and now and then does a trick of its own, with
nobody telling it to. It is drawn in the shape of its surface, so it is never stretched on a door
or a long shelf, and it stands in a small pool of its own light. All round it is black.

### Make it yours

The pet's settings start with what it looks like. It changes on the wall as you choose, and each
choice is one step to undo.

- **Kind:** eleven small pictures: *Mote*, *Cat*, *Dog*, *Bunny*, *Dragon*, *Owl*, *Axolotl*,
  *Slime*, *Ghost*, *Octopus* and *Robot*. Each has its own way of going along and its own trick:
  the owl hops and turns its head right round, the slime presses itself flat and shoots up, the
  ghost thins out until you see through it, the octopus reaches arm over arm.
- **Surprise me:** a whole new pet, with colours that go together, clothes and a name. *Back to
  plain* gives every part back to the kind.
- **Parts:** *Ears or horns*, *Tail*, *Eyes*, *Pet pattern*, *Made of* (its own covering, *Light*
  or *Neon line*), *Hat*, *Round its neck* and *Glasses*. Only parts that fit the kind are offered.
  A part you chose is kept when you change the kind, and used again when it fits.
- **Colours:** *Pet colour*, *Second colour* (belly, marks and ears) and *Glow colour* (its light and
  its clothes; clothes that would not show on the coat take another colour).
- **Shape:** *Round to long*, and a size from *Baby* to *Giant*.
- **Pet name:** what lumap calls it in lists.

A show made before the new kinds keeps the first Mote, exactly as it was. Its settings say so;
pick a kind to make it one of the new pets.

### What it does

*Pose* is *By itself* for a new pet; *Idle*, *Walk*, *Sit*, *Leap*, *Sleep* and *Greet* keep it at one
thing, right where it stands. *Mood* (*Calm*, *Playful*, *Curious*, *Sleepy*) sets how briskly it
walks and how often it rests. *Path* is where it starts along its path, *Scale* its height as a share
of its surface's shorter side, and *Patrol speed* how fast it walks (0 keeps it in one place).

*Path waypoints* draw its path (*+ Waypoint*, *Reset path*, an x and y per point, and a button that
says *Remove waypoint* for each; with none it walks a flat ledge near the bottom). After a scan,
*Snap path to scanned ledge* puts its path on the longest ledge under its surface, *Roam every ledge*
walks them all and leaps between them, and *Ledge to walk* picks one (*Choose a ledge* until you do).
Without a scan or a ledge the button is greyed out and says why (*Scan this projector in Rig first,
...*, *The scan found no ledge under the surface Mote is on.*).

### From a rule or another app

Rules and OSC can change a pet. By name: `/source/<id>/kind`, `pose`, `mood`, `ears`, `tail`, `eyes`,
`pattern`, `made_of`, `hat`, `neck` and `name`. The value is the choice as its list shows it, such as
`top hat` (`fur` for its own covering); `own` gives ears, tail, eyes or pattern back to the kind, and
the kind `classic` is the first Mote. By number: `position`, `scale`, `patrol`, `body` (0 round, 1
long), `glasses` (0 or 1), `color/r`, `second/r`, `glow/r` (and `g`, `b`), and `surprise`, where each
number is always the same whole pet. Set `kind` first on a first Mote: it has no parts of its own.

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
