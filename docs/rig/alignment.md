---
updated: 2026-12-20
related: [calibration-studio.md, ../perform/go-live.md]
---
# Check the alignment

Measure how well the picture sits on the real edges, and put it right.

**Check the alignment** (Rig and Design: *Check alignment of all surfaces* with nothing
selected, or *Check alignment* in a surface's inspector). Each surface's outline
goes up on its projector as a thin line over plain grey, and the camera photographs the wall
with the lines and without. For every side lumap finds the object's real edge in the grey photo
and measures, sample by sample along the side, how far the line landed from it in camera
pixels (+ is outside the object). A straight side gives an offset at each end, so a line that
landed slanted is straightened and not only moved; a curved outline (a mask of many points, a
Bezier mesh's edge) is measured point by point. The *Alignment check* sheet shows the photo
with every side drawn on it: signal within the tolerance (1 camera pixel), the live colour
when off, grey when not measured, each labelled with its offset, and a list of every side with
its offset or why it was not measured: along the projector's own frame, outside what the scan
saw, too short, no edge found, no line seen, or over-exposed (dim the room or the grey). Those
sides are never counted as aligned. *Apply corrections* moves the corners (or the mask points,
or the mesh's edge) by what was measured, carried into projector pixels by the scan, as one
undo step; *Check again* measures afresh; *Apply and check until aligned* repeats both until
every side is within the tolerance, three rounds at most. A check belongs to the surfaces as they
were when it was made: if one has changed since (its mask or mesh edited, a corner moved, an undo,
the surface deleted or another show opened), *Apply corrections* moves nothing, says so on the
status line and drops the old check, and *Check again* measures the surfaces as they are now. Outlines that share an edge are
photographed separately. A wide lens bends straight edges in the picture: lumap takes the bend
the room scan measured out of it first. It needs the projectors' windows open, a room scan and the camera, and
waits while a show is running.

## What does not fit the wall

Under *Verify & refine* a surface's inspector lists, in the warning colour, what its projector shows
that does not fit the scanned wall: light across a step or into a blend's soft edge, glare on pale
paint, hard edges that miss the room's, lines too thin for the focus. It is advice, and the same the
Go live check gives.

## When the projector is bumped

Somebody knocks the projector, and every picture slides off its object. *Put it back* puts them
back without a new scan: the projector shows about two dozen small dots, then the same dots dark,
and the camera takes a photo of each. The dots sit on places the scan chose for it at its end
(well read, matte, spread over every large surface). From where the dots landed lumap works out
what moved:

- **The projector** (turned, zoomed or pushed a little): every surface of it moves by that much,
  every corner and every point of a curved mesh, so curves stay curved. It is one step:
  **Undo** takes it back, scan included, and **Redo** brings both again.
- **The camera**: the surfaces stay; the scan is moved to where the camera is now. When the
  dots, the camera's move taken out, sit within a camera pixel of where the scan saw them, the
  projector has not moved and is left alone.
- **One object** (only its dots disagree): nothing changes, and the message names the surface to
  fit again. lumap checks that a thing that moved is not taken for a bumped
  projector, but it can still be misled, most of all by something that fills a quarter of the
  picture or more: after moving that, scan again. If a repair looks wrong, **Undo** takes it back.
- **Nothing** (under one camera pixel): nothing changes.

When the photos cannot tell (half the dots unread, somebody standing in most of the picture, a
fit that is not clearly better than what is there, something big that moved or stands in the
picture, a room so dim or plain that the camera's own move cannot be told, or a projector move larger or more slanted than a knock gives)
nothing changes, and the message says why and to scan again. A scan made before lumap kept these places has them chosen from its own
photos at the moment of the check, which works the same.

*Put it back* is on the bar *The projector was bumped. Put the picture back?*, beside the
sentence of the position check when it found the projector moved, behind **Re-align** in the
go-live check, at the top of the live screen, and on the phone remote (*Projector bumped?*, for
the full and show links). It runs only when you press it, never under **Blackout** (the dots are
light) and never while a show is running (stop the show first). While something else has the
wall (a scan, its *Review surface positions* sheet, Place by light), the status line says what
*Put it back* waits for, and the bar stays up until it starts; nothing else lights the wall
meanwhile. When the photos could not tell, the go-live check's **Re-align** line offers *Scan
again* instead.

**Re-align** in [It looks wrong](scan.md#it-looks-wrong) takes the same two photos, and the window
stays open for the answer. When they could not tell, it says why and offers **Scan again**: that
scans the projector and moves its surfaces to follow. The scan puts bright patterns on the wall, so
it starts only when you press that button, never by itself, and not under **Blackout** or in show
mode. While something else has the wall, *Re-align* says what, and does nothing later: press it
again when the wall is free.

A show that was saved before the repair is saved with it. If it had other changes nobody saved,
lumap saves nothing by itself: the message ends *Save to keep it.*, and the repaired scan is
kept in its folder when you save. Close without saving and the show and its scan are both as
you last saved them.

## When the projector moves later

While the [ambient scene](../ambient/room-switch.md) is up and a camera is set, lumap checks one
scanned projector every three minutes, with a short white and black picture. A slip of a few pixels
is put right by itself, and a message says so. After a bigger move a bar asks *The projector was
bumped. Put the picture back?*, with these choices:

- *Put it back* takes the two photos above and puts every surface back where it belongs.
- *Choose new places* offers a new place for each piece that no longer lands on its own face of
  the wall. You see the proposals first, on a sheet called *Redesign ambient layout*, each with
  how the new face compares in size and how sharp and flat the scan measured it; *Apply
  redesign* takes them, *Hand to lab* copies a note about the move for a script.
- *Leave it where it is* leaves everything as it is.

## Before going live

**Before going live** the check adds a camera line: *Check with the camera* tests that each
projector is still where it was scanned; *Re-align* puts the picture of a bumped projector back
with the two photos above; if they cannot tell, or the camera itself moved, *Scan again*. During
a scan itself, a bump of 1 to 4 camera pixels is corrected automatically on the later photos; a
bump under 1 px carries on, and a bump over 4 px starts the stripes over.
