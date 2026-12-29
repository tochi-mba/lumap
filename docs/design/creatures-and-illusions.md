---
updated: 2026-12-29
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
- **When the object is gone:** a dome whose object was deleted cuts to black immediately and
  draws nothing. Select the dome: its card says *The thing this dome sat on was removed. Put it
  on another thing, or take the dome off.* with both buttons, and *Object* takes another one,
  also on another projector. When it returns, it fades up smoothly instead of flashing on.
- **How bright:** the whole dome gives at most about a tenth of the light of a white wall, however
  large its object is. Individual pixels softly bend below full white (`78%` peak), an `8x6`
  block rise limiter keeps brightness from jumping in a single frame, non-finite values fail
  closed to black, the outer 1-pixel border stays unlit, and settled floor snow tapers smoothly
  to the dome edges instead of forming a flat white bar. Only the running app draws it: in a
  picture from `lumap render` its place is black.

Addresses: `/source/<id>/dome_scale`, `falls`, `shake_with_controller`, `matte_surface`, `object`,
`shake`.

## Glass Ball

A solid glass sphere that rolls along a real shelf and bends your own room photo upside down inside
it (`crates/lumap-vision/src/depth_glass_ball.rs`, `crates/lumap-core/src/glass_ball.rs`,
`crates/lumap-session/src/room/glass_ball.rs`).

- **How it looks:** inside the sphere each point looks up the opposite side of the scan photo with
  stronger bend toward the rim, lifts contrast and colour so pale walls stay readable, adds a thin
  Fresnel rim, a lamp-side highlight, turning internal bubbles, and a focused caustic spot beneath
  the ball. Everything outside stays black.
- **Settings:** *Radius* (`40` to `140` px, default `85`), *Lean* (`0` to `1`, default `0.4`),
  *Glass* (*Clear*, *Amber*, or *Smoke*), and *Tilt with the controller* (default on).
- **Without a scan:** the card shows *"Scan the room to let it use your shelf"*, and the ball falls
  back to the paired surface's lower edge and a soft dark studio gradient rather than drawing an
  empty wall.
- **Privacy:** the ball shows the scan photo of your own room. It stays on this computer; if you
  share the show, the photo goes with it.
- **Safety:** RGB channels are capped at `235` (no pure white clipping), beat nudges are limited to
  one every `0.45 s` (under `3` flashes a second), borders/clutter/people masks stay dark, a hand
  stops the ball completely, it fades over `2 s` when toggled, and *Blackout* clears it at once.
  Only the running app draws it: in a static `lumap render` frame its stand-in source stays black.

Addresses: `/source/<id>/radius`, `lean`, `glass`, `tilt_with_controller`, `surface`.

## How creatures move

A creature lives in one place at a time, even when a room uses more than one projector:

- **One mind across projectors:** Each creature is stepped once inside the live runtime, and each
  projector draws only the part that falls inside its frame. Crossing from one projector to the
  next leaves no gap and never draws a second copy.
- **One surface per projector:** Putting the same creature on a second surface of the same
  projector is refused with *"`<Name>` is already on this projector (on `<Surface>`). A creature lives
  in one place."* Choose the option to move it here to move it, or *Leave it* where it is.
- **Roads and restarts:** After a scan, the ledges, lips, corners and peaks form one road graph of
  *walk*, *climb*, *leap* and *hidden* legs. Every leg lasts its real length divided by speed,
  including hidden legs behind cover, so a creature never jumps straight out of somewhere else.
  Its place at any hour comes from the date and the hour, so restarting brings it back where it
  would have been. With no scan, it walks the mapped surfaces' outlines instead, and its card notes
  that a scan gives it the real shelves.
- **Hides behind and light pools:** Tick the mapped surfaces a creature can hide behind (surfaces
  standing off the wall start ticked). When none are ticked, the card tells you what to tick, and
  the scan's clutter mask is used as a fallback. Because a projector cannot darken a wall, a
  creature with a shadow carries a soft pool of light fading over at least 120 projector pixels
  and stopping at depth steps.
- **Lamp target:** A surface pin named `lamp` sets where a creature watches; otherwise it uses the
  located controller. Because the controller is located once and not followed, the card says
  *"The controller was found at `<time>`. If you moved it, press Locate again."*
- **Shows and blackout:** During a show, a creature obeys its cue; *Blackout* hides it completely.
