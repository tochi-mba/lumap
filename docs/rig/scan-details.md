---
updated: 2026-12-15
related: [scan.md, calibration-studio.md]
---
# How a scan works

What the scan sheet shows while it runs, and how the scan checks its own result.

## Watching a scan

The scan sheet shows what lumap learns as it learns it, in two pictures.
*On the wall* is the camera's live picture with the projector's own pixel grid drawn over the
real wall: every stripe pair the camera reads adds the lines between its stripes, which are
exactly where projector columns and rows land, so the grid doubles (1 line, then 3, 7, 15, 31)
and bends over corners and around objects. The middle and quarter lines carry their pixel
number. The room outside the projection is dimmed; a hatch in the warning colour marks parts of
the projection the camera could not read. *Through the projector* is the same wall from the
projector's point of view, developing like a photograph out of the camera's colours: bars
while the stripes across are read, then tiles that sharpen into the picture. Parts the camera
cannot see stay dark and dotted, so a cut-off edge shows early. Point at a spot in either
picture and the other shows where that spot is, as a box that shrinks pair by pair.
Under the pictures: how exactly every pixel is placed so far (*Every pixel placed to within
±60 px across, ±540 px down*, halving as the scan goes and stopping where the camera's eyes
stop); a ladder with one rung per pattern, filled by how clearly the camera read that size of
stripe (hollow: too fine for this camera, lumap fills in from the wider ones; a dot: the pair
was photographed twice); what the camera is doing with the pattern that is up (*Projected*,
*Seen*, *Steady*, *Photographed*) with its measured delay; and what the white and black photos
said about the room's light and how much of the view the projection fills.

## How the scan checks itself

When a scan ends, lumap looks over what it read before it says
it is done. It cuts the projector's picture into squares of about 64 pixels and scores each for
doubt: places it read nothing or only guessed, places that read only the coarse stripes,
readings that disagree with their neighbours, glare (places **clipped** in the photo: so bright that
they are plain white, with nothing left to read), places the daylight washed out, places too dark to read, and the edges of things standing in front of
others, with a little more weight where a surface's outline runs. Doubtful squares of the same
kind join into boxes, and the worst are checked again close up, one by one, each with settings
of its own: glare is lit dimmer (a glossy white box at 110 of 255, or lower where it still
clips) on a black surround, dark and washed-out places at full brightness photographed slowly,
an edge with finer stripes. Before any stripe, the box is lit and then dark: where the projector
brightens it by less than three grey levels (pale paint far off in daylight) the place is left,
"too bright here to read". At most six places and about four minutes. The sheet says *Checking
3 unsure places close up: the white box (glare), ...* with the time left; *Skip the close-up
checks* stops them. A close-up is merged only where it agrees with the map around it: a finer
reading replaces a coarse one, a hole is filled, and where it disagrees (a camera knocked
between the two) it is flagged and the scan is left as it was. `scan.toml` lists each place
checked, why, with what settings and what it changed (`[[closeups]]`). Untick *Check unsure
places close up after a scan* in Settings to turn it off. *Scan closer* in a surface's
inspector checks that one surface close up whenever the room is not showing.

## Room up and per-face level rays

Straight edges longer than 40 pixels in the full-size white scan photo are straightened using the
fitted `LensDistortion`, assigned endpoint uncertainty `0.3 / sqrt(points)`, and solved as 3D unit
rays rather than 2D pixel vanishing points so walls facing nearly straight on never blow up at
infinity. Near-upright lines across the room share one *up* ray; non-upright lines on each face
(at least 3 lines or 25 % of the face's width, within 3 degrees of square to *up*) give that face's
*level* ray and plane normal `n = K^-1 v_level x K^-1 v_up`, used by *Square to the object* and
*Make level* (`square_on_wall` / `level_on_wall`).

## Reading sub-pixel positions from grey values

After the direct-light rough decode places each camera pixel inside a stripe band, lumap refines
that position from the exposure-normalized pair differences `P_b/g_b - Q_b/h_b`. For each 32 px
camera tile and axis, `focus::TileContrast` estimates the local Gaussian blur (from eight levels)
from how fast contrast drops between coarse and fine stripes, while local slope sets the width of
a one-camera-pixel box. Quarter-pixel template correlation (`graycode_softread.rs`) scores
switching, unclipped pairs weighted by `1 / noise^2` within `max(0.75 * band, 12)` projector px
of the rough reading, then fits a parabola through the best three steps. A refined reading is kept
only when its positive correlation exceeds `0.9`, no competing peak more than 4 px away comes
close, and it agrees with the rough bits; otherwise the rough reading stays marked coarse.
Close-up scans reuse the same reader, and `Correspondence::sample` / `ProjectorMap::sample`
interpolate bilinearly between pixel centres while falling back to the containing pixel across
depth jumps, holes, and borders.
