---
updated: 2026-12-22
related: [library.md, ../interactive/audience-view.md]
---
# Mote and 3D illusions

A small creature that walks the wall, and objects that look solid.

## Mote, the pet

A small creature drawn live, walking a path on its surface. Add it with the *Mote Pet* tile or
*+ Add* > *Mote Pet*. Putting the *Mote Pet* (or a 3D illusion) tile on another surface always
makes a separate creature with its own id (`pet-2`, `illusion-2`, and so on), so changing one
leaves the others alone; selecting several surfaces before clicking the tile shares one new
creature across them, and plain looks stay shared. Settings: *Pose* (*Idle*, *Walk*, *Sit*, *Leap*, *Sleep*, *Greet*), *Mood*
(*Calm*, *Playful*, *Curious*, *Sleepy*; it also sets how briskly it walks), *Path* (where it
stands along its path), *Scale*, *Pet colour*, *Path waypoints* (*+ Waypoint*, *Reset path*, an x
and y per point, and a button that says *Remove waypoint* for each; with none it walks a flat ledge near the bottom), and *Patrol speed* (in the
*Walk* pose it walks the path and back by itself; 0 walks on the spot). After a scan, *Snap path
to scanned ledge* puts its path on the longest ledge under its surface, *Roam every ledge* walks
them all, and *Ledge to walk* picks one (*Choose a ledge* until you do). Without a scan the button is greyed out, with
**Scan this projector** under it; without a ledge it says *The scan found no ledge under the surface
Mote is on.* Addresses: `/source/<id>/pose`, `mood` (by name), `position`, `scale`, `patrol`.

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
Without a scan or a ledge, the button is greyed out and explains why. Scan the projector in Rig
if it has no scan, or choose a surface that has a ledge.

### Character and life of its own

Open the **Character** fold on the pet's row in *Interactive > Wall Residents* to shape what the
pet chooses to do (saved with the show):

- **Name:** what lumap calls the pet in cards and reactions.
- **Four sliders:** *Lazy to lively*, *Shy to bold*, *Sweet to cheeky*, and *Quiet to noisy*,
  with a plain-English summary underneath (for example, `Lively, shy, sweet, quiet`). A lazy pet
  spends far more of the day napping and stretching than a lively one; a shy pet hides more; a
  cheeky pet nudges nearby widgets and then looks guilty; a noisy pet vocalises more often.
- **Play and care buttons:** *Stroke*, *Throw a ball*, *Feed*, and *Call it*. All four work with
  no camera. Before the pet is placed on a surface, they stay greyed out with *Put the pet on a
  surface first*. On the phone remote, *Full* and *Room* links get all four; *Guest* links get
  *Stroke* only.
- **Kind and safe:** being away for a week changes nothing (no hunger death, no begging, no sulk).
  During night hours (23:00 to 07:00) the pet sleeps unlit (dark, not dim). While a show runs, a
  cue's pose wins over the character, and *Blackout* hides it. When a camera is connected, the
  card notes that hands and people stay on this computer.

Character addresses: `/source/<id>/character/energy`, `boldness`, `cheekiness`, `voice`, and
phone actions `/source/<id>/pet/stroke`, `throw_ball`, `feed`, `call`.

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
