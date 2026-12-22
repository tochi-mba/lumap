---
id: snap-to-edges-on-the-real-wall
title: Snap to edges - a surface's sides move onto the real edges in the scan's photo
status: untested
priority: 2
area: scan
gear: [projector, webcam]
session: camera-and-scan
todos: [depth-checked-against-the-photo-edges]
added: 2026-12-22
last_tested: ""
---

Takes about 15 minutes. Do not look into the projector's lens when you go to the wall.

## Setup

- A scan of a wall with clear straight edges on it: a picture frame, a door in its frame, a
  shelf. The camera has not moved since.
- The projector's window open. Open **Design**.
- Three four-corner surfaces: one roughly on the picture frame (a few centimetres off on
  each side), one on the door, and one on bare wall.
- Put **White** on each (Library, filter *Light*), so that you can see its edges on the wall.

## Steps to try

1. Click the surface on the picture frame. In the inspector open the *Fit to scan* menu and
   press **Snap to edges**. *See:* its sides move onto the frame, and a line says what it did,
   such as *Moved 3 sides. Left the top: no clear edge there.*
2. Go to the wall. *See:* the white ends on the frame's edge, within about a finger's width,
   on every side that was moved.
3. Press **Snap to edges** again. *See:* *Already on the edges*, and nothing moves.
4. Press `Ctrl+Z` until the surface is where it started. *See:* one press takes the snap back.
5. Right-click the surface on the door and point at **Snap to edges** in that menu. *See:* its
   name says how many sides will move, and the canvas shows them dashed. The wall shows nothing
   new. Press it. *See:* the same sides moved. Where the door and its frame are as likely, that side stays, and the
   line says so.
6. Do the same with the surface on bare wall. *See:* nothing moves, and it says why.
7. Press **Look closer**, then **Snap to edges** on the first surface again. Compare on the
   wall.

## What good looks like

- A side moves only when the photo shows which edge is meant; otherwise it stays, and the
  line names it.
- What the line says is what you find on the wall.
- One `Ctrl+Z` takes the whole snap back.
- After the snap, a few presses of the arrow keys are enough for the last bit.

## What a fail looks like, and what to note

- A side moved onto the wrong edge (the door, not its frame) without a word.
- A line that says *Moved* for a side that is plainly off on the wall.
- Sides that stay although you see their edge plainly: note how many moved and how many should have.
- Note: a photo of the wall before and after, the line word for word, how far the camera is
  from the wall, and the newest log in `%LOCALAPPDATA%\lumap\logs`.

## Edge cases to poke

- A surface that crosses the edge of what the camera saw.
- A part of the photo that is burnt out (a lamp, a window).
- Move the camera a hand's width, then snap: lumap should say that the camera has moved.
- A surface with a curved edge, or a mesh: is **Snap to edges** offered at all?
- Choose all three surfaces and press **Fit all to scan** (see the sheet
  `scan-the-room-card-and-fit-all-to-scan`).

## Back to normal

- `Ctrl+Z` for each snap you do not want. Take **White** off the surfaces.

## Where this stands

- New sheet, written from the app's words and the guide (Design, The whole room); nobody has
  tried it on the rig.
- Open to-do near it: `depth-checked-against-the-photo-edges`.
