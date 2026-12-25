---
updated: 2026-12-22
related: [scan.md, alignment.md]
---
# The Calibration Studio

One window for scanning and for the checks you run after a scan.

## The Calibration Studio

**Before you start:** a camera that sees the wall ([The camera](camera.md)).

1. In Rig, press **Check & fine-tune...** beside **Scan the room**. Or right-click the Camera card and choose
   **Open the Calibration Studio**.
2. If no projector is scanned yet, it opens on **Quick Scan**. Press **Start Quick Scan**: it is the same scan as
   **Scan the room**.
3. After a scan it opens on **Check & fine-tune**. With several scanned projectors, choose one at the top.
4. Press the check that matches what you see.

**You should see:** the answer in the same window, or the check's own sheet.

## Which check to use

The first four take seconds and change nothing. The last one takes minutes and makes the scan finer.

| What you see | Press | What it does |
| --- | --- | --- |
| The picture slid off its surfaces | **Check projector drift** | Checks in two seconds whether each projector is where it was scanned |
| Edges look a little off | **Check alignment of all surfaces** | Measures every side against the real edge: see [Check the alignment](alignment.md) |
| You wonder whether one projector moved | **Did it move?** | Shows white and black on that projector. Step out of the light first: it says so when something stands in it. The go-live check calls it **Check position** |
| Bright spots, or light where it should not be | **Check glare** | Photographs the wall dark and with the show, and lists the spots |
| Small or fiddly things were not mapped well | **Sharpen unsure spots** | Takes close-ups of the places the scan read badly. You can stop it at any time |

Under the checks, **See them in Design** goes to Design with the found surfaces, **Show it on the wall** plays the
[reveal](scan.md#the-reveal), and [**It looks wrong**](scan.md#it-looks-wrong) helps when you do not know what the fault is
called.

## What to do about glare

Each spot that **Check glare** finds is listed with the surface it is on and how bright it is. Beside it are two buttons, and
each is one undo step:

- **Dim** and the surface's name turns that surface down by a quarter, never below 10 %.
- "Cut this spot out of" and the surface's name blacks out only that patch. When the spot is on no surface, the button cuts it out
  of every surface on that projector.

With nothing found it says *Glare check clean on* the projector.

**Note:** the kind of spot is written in a technical way at the start of the line. You do not need it: the surface and the
brightness are what matter. The projector's own settings in Rig say the same in plain words.

## If the camera has a problem

A box says what is wrong, and offers **Retry camera**, a choice of another camera, and **Manual 4-corner pin**, which skips the camera
so that you drag the corners by hand. The words are explained in
[What the camera card says](camera.md#what-the-camera-card-says).

- **Camera feed is frozen**: press **Retry camera**. If that does not help, unplug the camera and plug it in again.
- **No camera detected**: plug one in, or use [a phone](phone-camera.md).
- The checks do not start: look whether **Camera busy** is ticked on the Camera card, and whether the wall is blacked out.
- The picture is on its side: unfold **Turn the camera's picture**.
