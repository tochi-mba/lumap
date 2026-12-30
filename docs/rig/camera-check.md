---
updated: 2026-12-29
related: [camera.md, scan.md, several-cameras.md]
---
# Check that a camera sees the wall

A scan is only as good as what its camera sees. lumap can prove that a camera sees the projectors'
light before it scans, and says what to do when it does not.

## What the card says

1. In Rig, find the camera's card, or its row for an extra camera.
2. Press **Check now**, and stay out of the light. Each projector in turn shows large grey squares that swap for 7 to 10
   seconds.
3. Read the card.

To turn the camera while watching the wall instead of the laptop, press **Aim it** on the camera card first (or choose **Aim the camera** from the `Ctrl+K` command palette): dots and an arrow guide the turn until the wall says **Got it**. If the projector's window is closed, lumap offers **Open it and check** and closes it again afterwards. If no squares appear, answer **Do you see light squares on the wall?** (`Yes` to aim toward them, `No` for **Bring the window to the front**). The same marks appear over the camera's picture and on `Full` and `Room` phone remote links. **Aiming tick sound** and **Aiming buzz** can each be switched off. Blackout and show mode stop aiming immediately, and the card says why. See [The camera](camera.md#choose-and-aim-a-camera).

| The card says | What to do |
| --- | --- |
| **Sees all of it** | Nothing. The camera is ready for a scan |
| **Sees part of it** | Do the one thing the card says, such as turning the camera left or moving it back |
| **Does not see it** | Turn the camera to the wall. If the wall showed no squares, switch the projector on and pick the input this computer is on |
| **Cannot tell** | Close the curtains or dim the lights, then check again |
| **Sees the wall: not checked** | Press **Check now** |

A lamp, a television or light thrown back by the room does not pass for the squares: lumap looks for exactly their rhythm and
their arrangement.

## Before a scan

A scan checks the camera by itself first, unless it saw all of it already and has not moved. If the
camera sees nothing, the scan waits: **Check again** once the camera is turned, or **Scan anyway**.
**Scan without the check** skips it once; **Check that the camera sees the wall before a scan** in
Settings turns it off.

## How long an answer counts

An answer counts while the camera stands where it stood and the same physical display stands in the projector's place.
A renamed display with the same hardware identity keeps its answer. If another display of the same size takes its place,
the answer is dropped. Legacy answers saved without a display identity are never trusted for beam masks or dimming
around people until you check again. Move the camera and the card says **Sees the wall: not checked** after two seconds;
put it back and the answer returns. Answers are kept beside the show's scans.

## What a camera is for

**Looks at** says what a camera is for: **The wall**, **People in the room** or **A desk**. One that watches people is
never told that it misses the wall, and lumap does not scan with it. **It looks elsewhere on purpose**, on the card or
when a scan waits, sets it to **People in the room**.
