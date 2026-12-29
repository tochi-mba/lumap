---
updated: 2026-12-22
related: [calibration-studio.md, scan.md, ../perform/go-live.md]
---
# Check the alignment

**Check the alignment** to measure how well the picture sits on the real edges, and put it right.

**Before you start:** a [room scan](scan.md), a camera that has not moved since, and the projectors' windows open. No show is
running.

## Check and correct

1. In Rig or Design, with nothing selected, press **Check alignment of all surfaces**. For one surface, select it and press
   **Check alignment** in its inspector.
2. Step out of the light while the outlines go up on the wall.
3. Read the **Alignment check** sheet. The photo shows every side, and the list says how far each one is off.
4. Press **Apply corrections**. It is one undo step.
5. Press **Check again**.

**Apply and check until aligned** does the last two for you, three times at most.

**You should see:** a plain first line such as *96 % proven within 3 mm. Not sure: the right side of the tall panel (too dark).* When the wall's scale is not known yet, it says *within a hair*. When nothing could be proved, it says *Could not prove this map. It may still look fine.*

If a projector may have moved since the check ran, the score is greyed out with *The projector may have moved since. Check again to prove this map.* and **Check again**.

| In the list or on the photo | What it means |
| --- | --- |
| **Proven** (solid line) | At least 95% likely within the goal after the last correction, with no spill |
| **Close** (dashed line) | Seen and measured, below 95% but likely within the goal |
| **Unsure** (dotted line), with a reason | Could not be proven (too dark, not seen, too noisy, light spilled, off edge, moved since, or not re-checked after move) |
| **Hidden** (no line) | Runs along the projector's frame or is hidden from the camera |

Open **Details** for the expert counts (`within, off, not measured`), the goal in camera pixels, round history, and per-side figures. The **Alignment check** sheet is never shown during a live show.

**If it goes wrong:**

- Many sides are not measured: dim the room, and check that the camera sees the whole surface.
- **Apply corrections** moved nothing: a surface has changed since the check. Press **Check again**.
- Every side is off by much the same: the projector or the camera was bumped. Read on.

<details>
<summary>How it works</summary>

Each check shows a short sequence of calm still pictures (up to eight for a room of touching surfaces, with a progress line
such as *Checking every edge: photo 3 of 8* and the time left). Each picture lights a group of surfaces slightly inside their
outlines while lighting everything else at the same level in its partner picture, so the overall brightness and phone
exposure stay steady without flashing full white. If a lit face clips white, that pair repeats once at half level.

For every side, lumap moves both partner photos into linear light, subtracts the scan's dark frame, and finds where
`(A - B) / (A + B)` crosses zero on the object's own face. Measuring inside the outline at two distances (6 and 14 projector
pixels, or 3 and 6 on narrow faces between 16 and 40 pixels wide) and projecting back to the outline removes depth-edge jumps
and paint-colour bias without needing a scale estimate from the scan. A straight side gives an offset at each end, so a
slanted side is straightened as well as moved; a curved outline is measured point by point.

Two built-in checks guard every reading: the spacing between the two inner edges must agree with the scan's local scale, and
the surface's interior on/off pattern must match the group it was lit in. When a side cannot be read, the sheet states why in
plain words (*too narrow to check*, *the light fell on something else*, *no edge*, *over-exposed*, or *runs along the
projector's frame*). Pressing **Stop the alignment check** ends immediately and restores the wall as it was. The check never
runs during a live show.

**Apply corrections** moves the corners, the mask points or the mesh's edge by what was measured, carried into projector pixels
by the scan. When neighbouring quad surfaces share a corner, moving that corner moves every neighbour sitting on it to the exact
same coordinate so no gap or doubly lit line opens, and one undo step puts all of them back. A check belongs to the surfaces as they were when it was made: if one has changed since (its mask or mesh edited, a
corner moved, an undo, the surface deleted or another show opened), it moves nothing, says so on the status line and drops the
old check.

</details>

## When the projector is bumped

Somebody knocked the projector, and every picture slid off its object. You do not need a new scan.

1. Stop the show if one runs, and lift the blackout.
2. Press **Put it back**. It is on the bar *The projector was bumped. Put the picture back?*, on the live screen, behind
   **Re-align** in the go-live check, and on the phone remote under "Projector bumped?".
3. Stay out of the light for two photos.

**You should see:** every picture on its object again. It is one step: **Undo** takes it back.

What lumap does goes by what moved:

- **The projector**, a little: moves all its surfaces along, curves too.
- **The camera**: leaves the surfaces, and moves the scan to where the camera is now.
- **One object**: changes nothing, and names what moved and where it is (for example,
  *"The cabinet on the left has moved; the projector has not. Nothing needs putting back."*).
  lumap checks that a thing that moved is not taken for a bumped projector, even when the room
  still correlates strongly with the scan, and rejects a candidate camera move when unchanged
  wall tiles still match the scan where they were. If a repair looks wrong, **Undo** takes it
  back.
- **Nothing**, or less than one camera pixel: changes nothing.

**If it goes wrong:**

- The message says that the photos cannot tell: [scan the room again](scan.md).
- **Re-align** in [It looks wrong](scan.md#it-looks-wrong) takes the same two photos, and the window stays open for
  the answer. When they could not tell, it says why and offers **Scan again**: that scans the projector and moves
  its surfaces to follow. The scan puts bright patterns on the wall, so it starts only when you press that button,
  never by itself, and not under **Blackout** or in show mode.
- While something else has the wall, *Re-align* says what, and does nothing later. Press it again when the wall is
  free.
- **Put it back** does not start: the status line says what it waits for. In a live show run by hand, press **Stop all** first so the room is given back.
- The message ends *Save to keep it.*: your show had other changes. Save it.

<details>
<summary>How it works</summary>

The projector shows about two dozen small dots, then the same dots dark, and the camera takes a photo of each. The dots sit on
places the scan chose for it at its end: well read, matte, spread over every large surface. From where the dots landed lumap
works out what moved. A scan made before lumap kept these places has them chosen from its own photos at that moment.

When the dots, with the camera's own move taken out, sit within a camera pixel of where the scan saw them, the projector has not
moved and is left alone.

The photos cannot tell when half the dots are unread, when somebody stands in most of the picture, when a fit is not clearly
better than what is there, when something big moved or stands in the picture (in which case lumap says nothing was changed and
to scan again), when the room is so dim or plain that the camera's own move cannot be told, and when the projector
moved further or more slanted than a knock gives. Then nothing changes. The log and `/lab/projector_check` also record the
measured camera shift and ECC correlation score for troubleshooting.

It never runs under a blackout, because the dots are light, and nothing else lights the wall meanwhile.

A show that was saved before the repair is saved with it. If it had other changes nobody saved, lumap saves nothing by itself, and
the repaired scan is kept in its folder when you save. Close without saving, and the show and its scan are both as you last saved
them.

</details>

## When the projector moves later

lumap can keep an eye on this while the [ambient scene](../ambient/room-switch.md) is up. It never does so unless you ask:
in Ambient, under **Timing, style & daylight**, tick **Check that the projector has not moved**. About every ten minutes
lumap then lights the whole wall white and then black for a few seconds, one scanned projector at a time, and the camera
looks. It puts a slip of up to 20 pixels right by itself, and a message says so. When it waits is in
[If the projector is knocked](../ambient/room-switch.md#if-the-projector-is-knocked).

After a bigger move lumap hides the visible ambient pieces on that projector (leaving pieces you hid by hand alone) and a bar asks what to do:

| Press | When | What happens |
| --- | --- | --- |
| **Put it back** | The projector was knocked | Two photos, every picture is back where it belongs, and the pieces the bar hid come back |
| **Choose new places** | The projector stays in its new place, and pieces no longer land on their own part of the wall | You see a new place for each visible piece on the sheet **Redesign ambient layout**, and nothing moves yet; **Apply redesign** brings back the pieces the bar hid |
| **Leave it where it is** | You like it as it is | No surface moves, no Undo step is added, the pieces the bar hid fade back softly (never under Blackout), and the bar goes |

Pieces you had hidden by hand stay hidden after all three choices. Closing lumap or opening another show while the bar stands never leaves paused pieces hidden in the saved show or room file.

On the sheet, **Apply redesign** takes the new places and **Cancel** goes back to the bar. **Hand to lab** changes nothing on the wall. It
closes the sheet, and the status line says how far the projector moved. It is meant for somebody who drives lumap with a program,
through [the lab](../developers/lab.md). Everybody else can leave it alone.

If something stays in the projector's light instead, such as a chair somebody moved, the bar offers **Scan again** and **It stays there**.

## What does not fit the wall

Under **Verify & refine** a surface's inspector lists, in the warning colour, what its projector shows that does not fit the scanned
wall: light across a step or into a blend's soft edge, glare on pale paint, hard edges that miss the room's, lines too thin for the
focus. It is advice, and the same the **Go live** check gives.

## Before going live

**Before going live** the check has a line for the camera:

1. Press **Check with the camera**. It tests that each projector is still where it was scanned.
2. If one has moved, press **Re-align**.
3. If the photos cannot tell, or the camera itself moved, press **Scan again**.
