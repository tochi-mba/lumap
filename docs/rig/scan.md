---
updated: 2026-12-22
related: [scan-daylight.md, calibration-studio.md, alignment.md, ../design/picking-surfaces.md]
---
# Scan the room

Let the camera find the wall, the doors and the boxes your projectors light.

**Scan the room** is the first button in Rig, on a card above the projectors. On the *Camera* card,
under the projectors, pick the camera and *Look through it* to aim it so every projector's picture
is inside the frame, then press *Scan the room*. With several cameras and none chosen, lumap says
so on the card, looks through each of them before the scan and uses the one that sees the
projector's light largest. It says which and why, and you can choose another. A camera you chose is
never changed, and a network camera that only the show names is not opened to compare. Each
projector in turn shows white, black and stripe patterns while the others stay black. The photos of
one projector take about a minute with a webcam and about a minute and a half with a phone, whose
picture runs further behind. Setting the camera first, and photos that have to be taken again, come
on top; a careful scan takes two or three times as long.
Keep the camera still and stay out of the light. Lights on or off, lumap brings every photo to
one exposure before reading the patterns, measures the room's light and adjusts to it, and the scan sheet says what it sees. The result per projector is kept in `<show>.scan/<projector>/`
(`photo.png`, `camera.png`, `white.png`, `black.png`, `cam2proj.png`, `sharp.png`, `direct.png`,
`glow.png`, `scan.toml`, `room.toml`), or, when that folder is already there, in a new
`<show>.scan/<projector>.take-...` beside it, and the
projector remembers its folder (`scan = "…"` in the project file). The folder is named after the
projector, so a projector whose name is not only letters, digits, `-` and `_` (or is a name
Windows keeps, such as `CON`) gets none: a show with one still opens and says so, and the
projector is scanned once it is renamed. A scan folder whose white or black picture is not the
size of its map (the files of two scans mixed) is not loaded, and the status says which picture
differs; a colour photo (`camera.png`) of another size is only set aside, and the scan loads
shown by its white picture. If the camera changes its picture size during a scan, that
projector's scan stops and says so, and its previous scan is kept. Blackout keeps the stripes off
the wall, so pressing it during a scan stops the scan, and the previous calibration is unchanged. While it is
on, the scan buttons are grey and say so. If you press *Stop scanning* with several projectors,
nothing of that scan is kept, also not of the projectors that were done. At its end the scan also picks
about two dozen well-read, matte places on the wall and keeps them in `scan.toml`: after a bump,
*Put it back* shows dots on them and puts the picture back from two photos (see
[Check the alignment](alignment.md#when-the-projector-is-bumped)).
Beside *Scan the room*, *Check & fine-tune...* opens the Calibration Studio on its checklist
(before any scan, on *Scan*): *Check projector drift*, *Check
alignment of all surfaces*, *Did it move?*, *Check glare* and *Sharpen unsure spots*, each with a line on
when to use it. A connected controller gets one row wherever it is shown (this card, the scan
results, the controller card, the Light Bridge): *Located*, *Placed by you*, *Not placed yet* or
*Controller off*, with a *Locate controller* and a *Place the controller* button. With lamps in the room the row is about all of them, and
the button looks for one after another: see [Controllers](controllers.md#locate-controller). Making your
own Unity or Godot game for the room: see [The game kit](../developers/game-kit.md).
*Check alignment* runs a two-second check per projector. A scan started before the camera is
ready waits for it and says why if the camera never starts: twenty seconds for a camera that
has said why it will not open, 45 for one that is still starting (a phone or Wi-Fi camera on a busy network
can take a moment). If the Studio says a Wi-Fi camera does not answer, check that the camera is
powered on and on the same network, or open **Wi-Fi cameras** in the Studio to probe it.

## Aiming the camera

If the first two photos show a view that would spoil the scan (the
projection runs off the picture, is tiny, comes out pure white, or cannot be seen) the scan stops before the stripes
and the sheet becomes an aiming aid. The projector stays white; the projection's outline
follows the camera as you move it, a bar and an arrow mark each side it runs off, and a dashed
frame shows how much of the picture to fill. A phone that stands upright sends black bars at the
sides, and lumap says so here, on the camera card and in the result: *Turn the phone on its side:
black bars take up more than half of the camera's picture.* The bars never stop a scan. When the view has looked right for a second and a
half the scan checks again by itself (once per projector; after that, *Check again*). *Scan
anyway* scans with the view as it is.

**lumap sets the camera.** A webcam that hunts for focus or changes its exposure while the stripes
are up spoils the reading, so on Windows lumap sets it before the first photo. The sheet says
*Setting the camera: focus* while it does, for about 20 seconds with each projector:

1. The camera settles on fine stripes by itself, and lumap photographs black and white the way the
   camera makes them. Then it holds the white balance.
2. lumap picks the longest exposure, from 1/64 to 1/16 of a second, at which a white wall is just
   short of pure white. It adds gain only when white is still dim after that. If the camera's own
   picture was as good or better, or the camera has no exposure that long, it keeps its own.
3. It moves the lens through its range and keeps the place where the stripes are sharpest. If
   autofocus was as good, the lens is held where autofocus had it, and if holding it makes the
   picture softer, autofocus stays on.

lumap also checks that the picture really follows what the camera says it did. If it does not,
everything goes back and the scan runs with the camera's own choices.

The camera gets its own settings back when the scan ends: finished, stopped, blacked out, when a
show starts, and when lumap closes. If lumap crashes or the camera is unplugged, or if it does not
take a setting back, lumap tries again when it next starts. A setting you change in the camera's
own app during the scan stays as you set it.

The results say what was set, what was left as it was, or that the camera could not be set. They
also say when the camera avoids flicker for 60 Hz mains in a country with 50 Hz, or the other way
round: that can leave faint bands in its picture, and you change it in the camera's own app.
Phones, network cameras and action cameras choose for themselves, as before. *Let lumap set the
camera for a scan* in Settings turns this off.

**When the wall comes out pure white.** Nothing can be read where a photo is
[clipped](scan-details.md#how-the-scan-checks-itself), so lumap deals with that before the stripes:

1. It waits up to three seconds for the camera to lower its exposure by itself.
2. If more than 15 % of what the projector lights is still pure white, lumap turns its own light
   down and looks again, at most three times. The room going darker is meant: the scan sheet
   says so, and the stripes stay at that level. The next projector starts at full light.
3. If that is not enough, the scan stops and says whose light it is. For the projector's own
   light, put a lamp on so that the camera lowers its exposure, or lower it in the camera's own
   app. For the room's light, close the curtain or switch the lamp off. A television or a lamp
   that is only a small part of the view does not count.

If the light changes during the stripes and white is photographed again, the new photo replaces
the old one everywhere, the colour picture of the wall too.

**When the camera is far off.** If the light fills less than 30 % of the picture, edges come out
coarse. lumap says *Come closer: the light fills only 20% of the picture...* while you aim, while it scans
and once with the result. It never stops a scan for this, and it says nothing when the light
already spans 70 % of the picture's width or height, because coming closer would cut it off.

## Review surface positions

After moving the projector, scan the room again. When the scan is done, lumap says it is comparing
it with the one before, which takes a few seconds; the wall goes on showing what it showed, and
*Keep the old scan* stops it. lumap compares the new scan with the one your
show has and opens *Review surface positions*: for each projector, what would happen to every
surface, by name, on a picture of the wall: the ones that move are outlined where they would go,
the ones that stay in amber. Nothing changes until you choose, and nothing goes in while a show is
running: the review waits until it is over.

- To move: the thing the surface is on (a door, a shelf) was found again for sure. The
  surface goes with it, and everything you did to it comes along: its corners or curved shape,
  cut-outs, pins, content, cues, and the MIDI and OSC controls that drive it.
- A question, such as *Is this the same door?*: lumap is not sure. Compare the yellow outlines
  in the two camera pictures. For two similar doors, check the handle and the nearby wall before
  choosing *Yes, move it*. *No, leave it where it is* moves nothing. One answer goes for every
  surface on that thing. On the picture of the wall, a dashed outline shows where a yes would put
  it. *Change answer* asks again.
- Right where it is: the projector's picture still falls there as before, so the surface is not
  touched at all. Scanning a room where nothing moved changes no surface.
- Stays where it is, with the reason: you already put it on its thing's new place, its thing was
  not found or is cut off by the edge of the projector's picture, it lies on bare wall or across
  several things, or it was added or renamed after the scan. It keeps its place, its content and
  stays lit. *Turn off what was not
  found* hides the ones whose thing is gone, and keeps them in the show.
- New in this scan: things the old scan did not have. Nothing is added by itself; they are in
  the scan's results.

*Use new places* takes the scan in and moves the surfaces. *Keep the old places* takes the scan in
and moves nothing. *Keep the old scan* (or Escape) puts the new scan away: the show, its surfaces and its scan folder
stay exactly as they were (see
[When a new scan replaces the old one](scan-details.md#when-a-new-scan-replaces-the-old-one)).
One Undo puts back the surfaces, the places of your lamps and the old scan together.

A surface left where it was after the projector moved no longer lies on what it was made for. Move
it by hand to where it belongs: the next scan then takes it along like the others. Until you do,
every scan leaves it alone and says so. If the camera moved as well, so that its old photo no longer
lies over the new one, lumap asks about everything: it then has only the size, shape, colour and
neighbours of each thing to go by.

A surface keeps the shape you gave it: lumap moves the shape as it is and never fits it anew to
what the new scan found. A thing found only in part is asked about. Locked and hidden surfaces move
with the rest, and the list says which they are. A surface you delete during the review and bring
back with Undo goes where it would have gone.

If you go live with a review open, it waits: Space, B and Escape are the show's, and nothing puts
the new scan away until the show is over. It also waits if you open another show meanwhile.

Another scan cannot start while the review is open: answer it or press *Keep the old scan* first.
If the scan cannot go in after all (the projector was removed or changed size, say), lumap says why
and what to do, and the show stays as it was. Illusion viewpoints are measured from where you
stand, so no scan moves them: the review names them when the picture moved.

## What it found

### Good, Usable or Scan again

The first line of the results is the scan verdict: a word with a shape beside it, and one
sentence that says why and what to change.

- **Good**: lumap read at least 85 % of the wall your projector lights and nothing went wrong.
  Go on.
- **Usable**: the scan works, but something is weak: holes in what was read, light that runs off
  the camera's picture, faint light, or something that changed while it ran (the room's light, a
  person in the beam). Go on, or put it right and press *Scan again*.
- **Scan again**: the camera moved during the scan, or less than half of the lit wall was read,
  or less than 15 % of the projector's picture. Change the one thing the sentence names and press
  *Scan again*. *Use it anyway* goes on with what there is.

With several projectors scanned, each has its own: pick a projector to see it. The numbers
behind the word are under *Scan details*
([what they mean](scan-details.md#the-numbers-of-a-scan)).

### On the picture

When the scan lands, the sheet shows the wall as the projector sees it with
the room's edges glowing on it, the found surfaces drawing themselves in with their names, and
everything standing off the wall shaded by how far it stands off (point at it for the distance
in projector pixels; *Relief* turns the shading off). Beside it: how
much of the projector the camera saw, the surfaces found, how long the scan took. *See them in
Design*, *Use measured blends* and *Close* are where they were.

### Map the room in one press

*Use these*, with the number of places that are on, makes a surface on every one of them. Each
gets the name of its place (`door`, and `door-2` for a second one) and the first content of your
show, and all are one undo step. With several projectors scanned, the button works on the one whose
results show and says which.

- **Leave one out.** Press its name in the list, or press the thing in the picture. It turns grey
  and stays listed; press it again to use it after all. Double-click a name to change it first.
- **Left out by themselves**, with the reason beside the name: places *too shallow to map* (the
  projector's light only grazes them, so a picture there is stretched and dim) and *too thin to
  map* (a sliver with little room for a picture). Switch one on to use it anyway.
- **In your show already.** A place that one of your surfaces is on is marked and is not made
  twice. Surfaces you have are never moved or changed by this.
- When the projector moved, the review above is what moves your surfaces along (*Use new
  places*). A surface it could not place is named here too, with what to do.

Then *Put something on them* opens the Library with all the new surfaces selected, so the look you
pick goes on every one. *Take them away again* is the same as Undo and is there while mapping
was the last thing you did. If the projector's window is closed, a button opens it: until then
nothing shows on the wall. While a show is live nothing can be added.

If the scan found no flat places, it says so: outline things yourself with
[*Pick Surface*](../design/picking-surfaces.md), or scan again with more of the room in the
camera's picture.

### The reveal

At the same moment the scanned projectors play it **on the real wall** for a few seconds. This is
the **reveal**: a line of light crosses the wall and leaves the room's edges glowing exactly on the real edges,
then the found outlines draw on, and the show comes back. It is the proof that lumap knows the
room, and an honest check: outlines that sit beside the real edges mean the camera or the
projector moved, so scan again. *Play the room on the wall* plays it again, becoming *Stop playing the room* while it plays. It never plays in show
mode.

Try-out tiles (*Snow that settles*, *Trace the room*, *Bouncing light*) preview on the wall without
changing your show (no undo step). Press the same tile again, pick another, press `Esc`, or leave
the sheet to take it off; *Keep it in my show* adds it in one undo step. While a show is live,
they stay disabled with *Stop the show first*.

## One more look, only when it helps

At the end of a scan, lumap checks whether one extra photo from another spot is worth taking:

1. If one flat plane explains at least 95 % of the readings within noise and neither shadow nor glare
   covers more than 2 % of the picture, it says *One look was enough: this wall is flat.*
2. If every found surface corner is already known within 1 camera pixel, it says *One look was enough.*
3. If a photo from another place would show something this one could not, it says where to stand
   and what that brings, such as *Stand about two big steps to the left of where the camera stood,
   facing the wall. That brings Shelf's left side into view.* *Take that look* opens
   [the walk around the room](several-cameras.md) with this scan as its first look. When the camera
   only has to be turned, *Scan once more* scans again.
4. If corners are in doubt and no photo would help, it says so, and *Set the corners by hand* opens
   Design with the wall photo.

*Good enough* puts the advice away. The scan is kept whatever you choose.

## Keep a scan's photos

Tick **Keep this scan's photos** under *Scan carefully* before you scan, and lumap keeps every photo
the scan takes. A later version of lumap that reads scans better can then read this one again,
without the projector or the camera. Without the tick, a scan still keeps the few photos it needs.

They are photos of your room. They stay on this computer, in the show's own scan folder, usually
30 to 150 MB for each projector. lumap leaves them out when you save the show under another name
or export the room. The choice is off each time lumap starts.

Once photos are kept, the camera card and the scan's result show how many there are and how big they
are, with two buttons:

- **Read this scan again** makes a new scan from them, with nothing on the wall. You see what it would
  move before anything changes, as after any scan, and Undo brings the old scan back.
- **Delete the photos** deletes every photo kept of that projector, from earlier scans too. The scans
  stay. lumap asks first, because this cannot be undone.

If the disk is full or too slow, lumap gives the photos up, says so in the result, and the scan goes on.
More in [How a scan works](scan-details.md#photos-kept-with-a-scan).

## Put the scan right

The result says where it could not read the wall, as numbered spots. Point at one to see what to do.

| Spot | What happened | What helps |
|---|---|---|
| *Too-bright* | The camera saw pure white. | lumap already turned its light down if much of the wall was like this. Lower the exposure in the camera's own app if it has one, then scan again. For one glossy thing, press *Sharpen unsure spots*. |
| *Washed-out* | The room's light was stronger than the projector. | Close the curtains or dim the lights, then scan again. |
| *Blurry* | The finest stripes were too soft to read. | Focus the projector or the camera, or press *Sharpen unsure spots*. |
| *lit by bounced light* | Light bounced off a bright wall or object nearby and flipped wide stripes. | Aim the projector more straight on, cover the reflecting wall, or scan that area again on its own. |

*Fix it with Claude* asks the [Co-Pilot](../interactive/co-pilot.md) to look at the scan, say what
went wrong and propose changes. It needs an API key, and nothing changes before you say yes.

## It looks wrong

Beside the wall line above the canvas (and inside *Check & fine-tune*), **It looks wrong** helps when the wall does not look right and you do not want to guess technical names. It first checks everything that needs no camera (no open projector, blackout, Master at 0, a held wall, missing media files, slow drawing, dead sound, or a scan that did not load) and offers that single sentence with a one-click fix button.

When none of those explains it (or when you choose *Pick what you see*), it shows six small drawings (*Nothing there*, *Slid off*, *Too dark*, *Blurred*, *A bright spot*, and *Frozen*) and runs the matching check, comparing with the live camera view when a camera is on. Each answer gives one plain-English sentence, one primary fix button, and *That did not help* to step to the next most likely cause.

Right-click the picture for the rest:

- *Play the reveal on the wall* shows the found edges on the real wall again.
- *Try an effect on the wall* starts snow, a light that traces the room, or a bouncing light.
- *Fix the scan with Claude* is the same as the button.
- *Shade the relief* and *Show the trouble spots* switch the shading and the numbered spots on the
  picture.

## One model of the room

Each projector's scan folder keeps `room.toml` alongside `scan.toml` (and copies it when you save a
room spot). It holds the fitted wall and object planes (`[[plane]]`), detected edge lines
(`[[line]]`) with how much of each line was backed by real points and which photos saw it, line
crossings (`[[corner]]`), faces (`[[face]]`) pointing to closed loops of lines with parent/child
links such as panels on a door, solver checks (`[[rule]]`), and your manual adjustments
(`[[edit]]`).

Keeping names, parent links, and edits in `room.toml` lets a saved scan reopen with the same
surfaces and names, and lets screens explain inferred boundaries (such as `"I worked this side out
from the other three"` when three sides were seen and the fourth was derived). If `room.toml` is
missing, damaged, or written by a newer version, lumap rebuilds the model cleanly from the scan's
photos, replays saved edits when compatible, and notes `"remade from the photos"`.

## Wall directions for squaring

When you choose *Fit to scan ▸ Square to the object* or *Make level* on a four-corner surface (or
*Fit all to scan* with several chosen),
lumap reads the room's upright edges from the full-size photo (straightened for lens bend) to find
one vertical *up* direction for the room, then finds each face's horizontal *level* direction from at
least three non-upright edges on that face (or edges totaling at least a quarter of its width)
within three degrees of square to *up*. Squaring then happens on the wall's own plane rather than
in the camera's perspective; *Square as I see it* stays available in the same menu when you want a
surface rectangular from the camera's viewpoint instead. If a face has too few straight edges,
lumap falls back cleanly to camera-view squaring.

## Checking each stripe pair as it runs

After each stripe pair is photographed, lumap checks on a small thumbnail that the pattern plus
its inverse still equals the white plus black baseline after adjusting for exposure
(`e(x) = (P/g + Q/h) / S - 1`). When at least 2 % of the lit view is off by 15 % or more, lumap
names the cause and acts right away instead of waiting for the decode:

- **A late camera frame** (collapsed contrast or residual shaped like the previous pattern):
  repeats the pair and waits longer for later patterns.
- **The camera moved** (errors of both signs along strong edges): measures the shift in camera
  pixels. Under 1 px carries on; from 1 to 4 px corrects the later photos and repeats the pair;
  over 4 px starts the stripes over from white and black.
- **The room's light changed** (smooth residual growing over several pairs or a large instant
  shift): photographs black and white again in place and keeps the baseline snapshot nearest in
  time.
- **Something moved in the light** (a compact blob): repeats the pair.

Each pair is repeated at most twice, and a projector scan repeats at most eight pairs in all.
Any pair still off after its repeats is recorded as suspect for the next stage. If over a third
of checked pairs fail (after at least six pairs), lumap turns the check off for that scan, logs
it, and finishes as usual. At the end of the projector's stripes, closing black and white photos
are compared with the opening pair in the same way.

While photos are being taken again, the line at the foot of the scan sheet says why and what to
do, for example *Taking photos again: something moved in the light. Stay out of the light until
the scan is done.* The rung of a pair taken twice names what spoiled its first try.
