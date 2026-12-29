---
updated: 2026-12-22
related: [scan-daylight.md, calibration-studio.md, alignment.md, ../design/picking-surfaces.md]
---
# Scan the room

Let the camera find the wall, the doors and the boxes your projectors light.

**Before you start:**

- Each projector is [on its display](projectors.md), switched on and in focus.
- A camera sees the whole of every projector's picture ([The camera](camera.md)). Stand it where it can stay.
- No show is running.

## Run a scan

1. In Rig, look at the scan card, first on the left.
2. In a sunlit room, tick **Scan carefully (slower, for daylight)**. See [Scan in daylight](scan-daylight.md).
3. Press **Scan the room**.
4. Step out of the light, and leave the camera and the projectors alone until it is done.
5. Read what it found, and press **Use these** to make a surface on every place.

**You should see:** each projector in turn pause briefly on black, then a steady mid-grey picture
while the sheet says **Letting the camera settle**, then go white, black and striped while the
others stay black. Then the room's edges glow on the real wall for a few seconds. The widest stripe
pair is balanced to light about half the wall so the camera's auto-exposure stays steady; if a
camera keeps changing its brightness, the scan continues and says: *"The camera kept changing its
brightness. Edges may be less exact."*

| How long | Time |
| --- | --- |
| One projector, with a webcam | About a minute |
| One projector, with a phone | About a minute and a half |
| Setting the camera first | Up to about a minute with each projector |
| A careful scan | Two or three times as long |
| Second pass at the end | 40 to 50 s (at most 20 photos) |
| Close-up checks by hand | Four minutes at most |

The scan sheet shows how long is left. **Stop scanning** ends the scan and changes nothing. So does a blackout.

**If it goes wrong:**

- "Fix the camera first": see [Aiming the camera](#aiming-the-camera).
- **Scan the room** is greyed out: hover over it to read why. A show is running, or there is no camera.
- The camera does not start: look its word up in
  [What the camera card says](camera.md#what-the-camera-card-says), then press **Try again**.
- [The scan fails in daylight](../reference/troubleshooting.md#the-scan-fails-in-daylight)
- [Outlines land beside the real edges](../reference/troubleshooting.md#outlines-land-beside-the-real-edges)

A scan that stops or fails never harms the one you had.

With several cameras and none chosen, lumap looks through each of them first and uses the one that sees the
projector's light largest. It says which and why, and you can choose another. A camera you chose is never changed, and a
network camera that only the show names is not opened to compare.

## Aiming the camera

If the first photos show a view that would spoil the scan, it stops before the stripes and helps you aim. The projector
stays white, and its outline follows the camera as you move it.

1. Turn the camera toward each side that has a bar and an arrow: the light runs off there.
2. Come closer until the outline fills the dashed frame.
3. Hold the camera still. After a second and a half the scan looks again by itself. If it does not, press
   **Check again**.

**Scan anyway** scans with the view as it is. What the camera cannot see is then missing. When the camera cannot see
any of the projector's light, **Scan anyway** is not offered: turn the camera towards the lit wall or switch cameras.

- **The wall comes out pure white.** lumap checks for burnt light before cut-off edges and turns its own light down
  first. If it still asks: for the projector's light, put a lamp on, or lower the exposure in the camera's own app. For
  the room's light, close the curtain or switch the lamp off.
- **The camera is far off.** lumap says to come closer when the light fills less than 30 % of the picture, because edges
  come out coarse. It never stops a scan for this.
- **A phone stands upright.** "The camera's picture is upright. Turn the phone on its side." is shown first, and dark
  gaps explained by the black bars are not reported as something blocking the light. You can still choose **Scan anyway**.

### Carry the camera in

During aiming, the projector shows a calm, still black-and-white grid of square tags below full brightness with the
line *"Carry your camera to its place. lumap is learning the room."* (repeated on screen as accessible text). As you
walk, lumap reads up to four pictures a second on a background worker and keeps a handful of sharp, widely spaced
views, switching automatically to larger tags when fewer than twelve small ones read. Once the camera stands still for
two seconds, the wall and aiming screen say *"Hold still... starting"* with a filling ring and the scan begins by
itself; press **Scan** to start sooner or **Stop scanning** to cancel. If the camera never moves or the walk is
blurred, the scan continues normally and the finish sheet says honestly: *"Sizes are a guess: lumap saw the room from
one place only. Carry the camera in next time, or move it a step and scan again."*

<details>
<summary>How it works</summary>

**lumap sets the camera.** A webcam that hunts for focus or changes its exposure while the stripes are up spoils the
reading, so on Windows lumap sets it before the first photo. The sheet says **Setting the camera: focus** meanwhile.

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

The camera gets its own settings back when the scan ends: finished, stopped, blacked out, when a show starts, and when
lumap closes. If lumap crashes, the camera is unplugged or it does not take a setting back, lumap tries again when it
next starts. A setting you change in the camera's own app during the scan stays as you set it.

The results say what was set, what was left as it was, or that the camera could not be set. They also say when the
camera avoids flicker for 60 Hz mains in a country with 50 Hz, or the other way round: that can leave faint bands in its
picture, and you change it in the camera's own app. Phones, network cameras and action cameras choose for themselves.
**Let lumap set the camera for a scan** in Settings turns this off.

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

When the camera is far off, lumap says nothing if the light already spans 70 % of the picture's width or height,
because coming closer would cut it off.

When the camera is not ready, the scan waits for it: twenty seconds for a camera that has said why it will not open,
45 for one that is still starting.

</details>

## What it found

Above the results, one line says how much the scan could measure before trusting any depth or size (for example, *One flat wall: no depth here.* when there is only a bare wall, or **Scan again** if the scan disagrees with itself). If two-scan depth does not line up with straight edges in the photo (over 3 degrees off), the results say *"Depth not sure: the walls did not line up with the edges in the photo. Shapes are kept flat. Scan again from another spot for depth."* Open **Room measurement details** under it for the measured numbers. See [What a scan can know](scan-details.md#what-a-scan-can-know).

The scan sheet shows the wall as the projector sees it, with the room's edges and the found surfaces on it. Beside it
stand how much of the projector's picture the camera saw, how many flat faces lumap found from the scan readings (for
example, *Found 9 flat faces, 2 curved things and 1 place lumap could not read*), how many surfaces it offers and how
long the scan took. Point at a name to find it on the picture. Each face carries a plain name (*Door, left*, *Panel,
middle*) on hover and in the list, never a raw plane number, and every list row can be reached by keyboard. If under
60 % of readings lie on flat planes, the result says *lumap could not find the flat faces in this scan, so it shows what
it found by colour. A scan with less daylight usually helps.* and offers **Scan again**.

The switches over the picture show more: **How deep** shades the relief (what stands off the wall), **Grey by depth** gives each face
a grey of its own, **How sharp** shows blur, **Where no light reaches** shows shadows, **What went wrong** shows the
trouble spots, and **Edges and corners** shows ledges and clutter. A switch is there only when the scan has something for
it.

Each scan also keeps the learned camera brightness curve (and remaining edge pull) inside `scan.toml`, plus an optional
16-bit linear-light `clean.png` built from the stripe pairs when scan photos are kept. Older scans without `clean.png`
keep working from `camera.png` silently. If a room has too few clear edges to measure the curve, the scan details say:
*"This room has few clear edges, so lumap guessed how your camera sees brightness. Edges may be up to a pixel off."* Open **Scan details** to see the reading share, curved and unread counts, median face error, and per-face miss in
projector pixels.

One solver fits planes, creases and shared edges together so neighbouring surfaces meet on the exact same line with no dark or double-bright seam. Beside a surface it says what it kept in plain words (such as *Square to the wall* or *Stands open by 4 degrees*: an open door stays open). Where two edges are too close to merge safely it says *Check this side: two edges are close together here*, and a face with fewer than three good lines says *A guess: drag the corners if it is off*.

### Map the room in one press

1. Look at the list of places. Press a name, or the thing in the picture, to leave it out or to use it.
2. Double-click a name to change it.
3. Press **Use these**, with the number of places that are on.
4. Press **Put something on them**. The Library opens with the new surfaces selected, so the look you pick goes on every
   one.

**You should see:** a surface on every place, with the first content of your show. **Take them away again** undoes it
while mapping was the last thing you did.

- **Left out by themselves**, with the reason beside the name: *too shallow to map* (the light only grazes
  them) or *too thin to map*. Switch one on to use it anyway.
- A place that one of your surfaces is on is marked "in your show" and not made twice. The surfaces you have are never
  moved by this.
- If the projector's window is closed, a button opens it. Until then nothing shows on the wall.
- If the scan found no flat places, [outline things yourself](../design/picking-surfaces.md), or scan again with more of
  the room in the camera's picture.

### The reveal

When a scan is done, the projectors play it **on the real wall** for nine seconds. This is the
**reveal**: the wall starts dark and wakes from a located controller (or the middle of the light),
a pulse spreads through the room bending over what stands in it and lighting the real edges, each
found surface locks on in order with corner brackets and its name, one breath and flash run across
the room with the lamps firing in time, and the picture melts back into the show.

It is an honest check. Outlines that sit beside the real edges mean that the camera or the
projector moved, so scan again. **Play the room on the wall** (**Play it again** after it has
played) runs it again, and **Stop playing the room**, any key, a click, **Go live**, or blackout
ends it at once. With reduced motion on, the pulse, flash, lamp flicker, and controller rumble are
skipped for a gentle fade. It never plays during a show.

### Try an effect

**Snow that settles**, **Trace the room** and **Bouncing light** play on the wall without changing your show. Press the
same one again, or `Esc`, to take it off. **Keep it in my show** adds it.

Right-click the picture for all of this in one menu: see
[Right-click menus in Rig](projectors.md#right-click-menus-in-rig).

## Put the scan right

The result says where it could not read the wall, as numbered spots. Point at one to see what to do.

| Spot | What happened | What helps |
|---|---|---|
| "Too-bright" | The camera saw pure white | Lower the exposure in the camera's own app if it has one, then scan again. For one glossy thing, press **Sharpen unsure spots** |
| "Washed-out" | The room's light was stronger than the projector | Close the curtains or dim the lights, then scan again |
| "Blurry" | The finest stripes were too soft to read | Focus the projector or the camera, or press **Sharpen unsure spots**. If pointing at the spot says "light reaches here off a mirror or a shiny thing", aim the projector more straight on or cover the shiny surface that throws the light back |

**Fix it with Claude** asks the [Co-Pilot](../interactive/co-pilot.md) to look at the scan, say what went wrong and propose
changes. It needs an API key, and nothing changes before you say yes.

## One more look, only when it helps

At the end of a scan lumap says whether a photo from another place is worth taking:

| It says | What to do |
| --- | --- |
| *One look was enough.* | Nothing |
| Where to stand, and what that brings into view | Press **Take one more look**. It opens [the walk around the room](several-cameras.md#walkaround) with this scan as its first look. If ignored for 20 seconds, the offer goes away and the scan stays kept |
| That the camera only has to be turned | Turn it, then press **Scan once more** |
| That corners are not sure, and no photo would help | Press **Set the corners by hand** |

**Good enough** puts the advice away. The scan is kept whatever you choose.

To let lumap learn your phone camera's lens (tightening sizes and shapes to about 3 %), nudge the phone slightly and scan
again while the projector stays still. See
[How lumap learns your phone's lens](scan-details.md#how-lumap-learns-your-phones-lens).

<details>
<summary>How it works</summary>

One look is enough when every part of the projector's picture was read and every corner of what was found is known to
within 1 camera pixel. A part counts as missing from about 1 % of the picture. When at least 95 % of the readings lie on
one flat plane, lumap adds that the wall is flat.

</details>

## Review surface positions

You scan again after moving a projector. lumap compares the new scan with the old one and shows, for each projector, what
would happen to every surface. Nothing changes until you choose.

1. Look at the picture of the wall. Surfaces that move are outlined where they would go. Those that stay are in amber.
2. Answer each question, such as *Is this the same door?*. Compare the outlines in the two pictures, then press
   **Yes, move it** or **No, leave it where it is**. **Change answer** asks again.
3. Press one of these:

| Button | The scan | Your surfaces |
| --- | --- | --- |
| **Use new places** | The new one | Move along with their things |
| **Keep the old places** | The new one | Stay where they are |
| **Keep the old scan**, or `Esc` | The old one | Stay where they are |

One Undo puts back the surfaces, the places of your lamps and the old scan together.

- A surface that moves takes everything along: its shape, cut-outs, pins, content, cues and controls.
- A surface that stays says why. Drag it to where it belongs in Design, and the next scan takes it along.
- **Turn off what was not found** hides the ones whose thing is gone, and keeps them in the show.
- New things are listed, and never added by themselves.

**If it goes wrong:** another scan cannot start while the review is open. Answer it, or press **Keep the old scan**. If a
show starts meanwhile, the review waits until it is over, and Space, B and Escape are the show's.

<details>
<summary>How it works</summary>

A surface moves when the thing it is on, such as a door or a shelf, was found again for sure. One answer goes for every
surface on that thing. A surface where the projector's picture still falls as before is not touched at all, so scanning a
room where nothing moved changes nothing.

A surface stays when you already put it on its thing's new place, when its thing was not found or is cut off by the edge
of the projector's picture, when it lies on bare wall or across several things, and when it was added or renamed after the
scan. A thing found only in part is asked about.

If the camera moved as well, so that its old photo no longer lies over the new one, lumap asks about everything: it then has
only the size, shape, colour and neighbours of each thing to go by.

lumap moves a surface's shape as it is and never fits it anew to what the new scan found. Locked and hidden surfaces move
with the rest, and the list says which they are. A surface you delete during the review and bring back with Undo goes where
it would have gone. Illusion viewpoints are measured from where you stand, so no scan moves them: the review names them when
the picture moved.

See also [When a new scan replaces the old one](scan-details.md#when-a-new-scan-replaces-the-old-one).

</details>

## Keep a scan's photos

Tick **Keep this scan's photos** on the scan card before you scan, and lumap keeps every photo the scan takes. A later
version of lumap that reads scans better can then read this one again, without the projector or the camera.

**Note:** they are photos of your room. They stay on this computer, in the show's own scan folder, usually 30 to 150 MB for
each projector. lumap leaves them out when you save the show under another name or export the room. The choice is off each
time lumap starts.

- **Read this scan again** makes a new scan from the photos, with nothing on the wall. You see what it would move before
  anything changes, and Undo brings the old scan back.
- **Delete the photos** deletes every photo kept of that projector, from earlier scans too. The scans stay. This cannot be
  undone.

If the disk is full or too slow, lumap gives the photos up and says so in the result. The scan itself goes on.

More in [How a scan works](scan-details.md#photos-kept-with-a-scan).

## What the scan verdict means

When a scan finishes, the top of its card gives one of three words (with a short mark so it does not rely on colour alone) and one sentence with the main fix:

- **Good** (`OK`): lumap read at least 70 % of the lit wall with clean contrast and no movement.
- **Usable** (`!`): the scan works, but part of the wall was missed, soft, washed out, or needed extra tries. Surfaces there may sit slightly off.
- **Scan again** (`X`): under 15 % of the lit wall was read, contrast was too low (under 12 levels), or the closing check saw the camera or light change during the scan.

Open **Scan details** under the verdict for the decoded share, contrast, lens residual, precision, suspect stripe pairs, closing check, and error-map summary. Before a scan, if the checked camera sees fewer than 70,000 pixels on the lit wall, lumap warns that the scan will be coarse and offers **Scan anyway** or **I moved it, look again**; cameras running 2 s or more behind add *(longer than usual: this camera is slow)* to the time estimate.

## Automatic wall cut-outs

When you map a room from a scan, lumap cuts holes in a parent wall for confident child surfaces inside it (such as a door panel, a picture frame, or a TV) and for sharp dark interior obstacles on a bright wall.

Hiding a flat panel fills the wall back in by default, while hiding an object in front keeps its cut-out dark. You can change that on the child's **Masks & Pins** tab (the options for what happens when the child is hidden), remove a cut on the wall's tab, or delete the child to fill the wall back in. One Undo brings it back.

## It looks wrong

When the wall does not look right and you do not know what the fault is called, press **It looks wrong**, on the line above
the canvas or in [the Calibration Studio](calibration-studio.md).

1. lumap checks everything that needs no camera, such as a closed projector window, a blackout, missing files or a scan that
   did not load. If it finds the fault, it says so in one sentence, with a button that puts it right.
2. If not, choose what you see from six small drawings: **Nothing there**, **Slid off**, **Too dark**, **Blurred**,
   **A bright spot** or **Frozen**.
3. Press the button it offers. If the wall is still wrong, press **That did not help** for the next likely cause.

**Pick what you see** goes straight to the drawings.

- *Play the room on the wall* plays the reveal (*Play it again* once it has played).
- *Try an effect on the wall* starts snow, a light that traces the room, or a bouncing light.
- *Fix the scan with Claude* is the same as the button.
- *Shade the relief* and *Show the trouble spots* switch the shading and the numbered spots on the
  picture.

## The scan's folder

Each projector's scan is kept in `<show>.scan/<projector>/`, or, when that folder is already there, in a new
`<show>.scan/<projector>.take-...` beside it. The show file says which one it uses.

| File | What it is for |
| --- | --- |
| `photo.png` | The wall as the projector sees it. Design shows it behind your surfaces |
| `camera.png` | The wall in colour, as the camera sees it |
| `white.png` | The camera's view with the projector white |
| `black.png` | The camera's view with the projector black: the room's own light |
| `cam2proj.png` | The map: which projector pixel each camera pixel sees |
| `cam2proj-error.png` | How far off each reading may be |
| `sharp.png` | How sharp the projector's picture is, place by place |
| `direct.png` | The light that comes straight from the projector |
| `glow.png` | Where bounced light got in the way of the stripes |
| `scan.toml` | How good the scan is, the lens, the close-up checks and the places used to put a bumped projector right |
| `room.toml` | The planes, edges and corners of the room, and your changes to them |

The folder is named after the projector. A projector whose name is not only letters, digits, `-` and `_` (or is a name that
Windows keeps, such as `CON`) gets no folder: rename it, then scan it.

<details>
<summary>How it works</summary>

A scan folder whose white or black picture is not the size of its map (the files of two scans mixed) is not loaded, and the
status says which picture differs. A `camera.png` of another size is only set aside, and the scan loads, shown by its white
picture. If the camera changes its picture size during a scan, that projector's scan stops and says so, and its previous
scan is kept.

Lights on or off, lumap brings every photo to one exposure before reading the patterns, and measures the room's light. If the
light changes during the stripes and white is photographed again, the new photo replaces the old one everywhere.

At its end the scan picks about two dozen well-read, matte places on the wall and keeps them in `scan.toml`. After a bump,
**Put it back** shows dots on them: see [Check the alignment](alignment.md#when-the-projector-is-bumped).

</details>

## One model of the room

`room.toml` lets a saved scan open again with the same surfaces and names, and lets lumap say when it worked a side out rather
than saw it.

<details>
<summary>How it works</summary>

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

</details>
