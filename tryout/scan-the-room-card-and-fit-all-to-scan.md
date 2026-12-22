---
id: scan-the-room-card-and-fit-all-to-scan
title: Scan the room from one card, keep the scan's photos, and fit several surfaces to the scan at once
status: untested
priority: 1
area: scan
gear: [projector, webcam]
session: camera-and-scan
todos: [depth-from-one-scan]
added: 2026-12-22
last_tested: ""
---

Takes about 20 minutes. The scan shows moving black and white stripes on the wall for a
minute or two: warn anybody who minds them, and do not look into the projector's lens. Keep
people and pets out of the picture while it scans.

## Setup

- The projector on and pointed at a wall with real things on it (a shelf, a door, a picture
  frame), the room dim, and the projector's window open.
- A webcam on a tripod or a shelf that sees all of the projector's light. It must not move.
  If you have a second camera, connect it too.
- A show with three or more surfaces roughly placed on those things. Open **Rig**.

## Steps to try

1. Find the card with the button **Scan the room** (tab *Scan*). Read it before you press.
   *See:* how long it will take (*Each projector shows stripes while the camera watches: ...*)
   and, with two cameras, which one it will use and why (*The scan uses ...: of your cameras
   it sees the projector's light largest*), with **Use that one** beside the other.
2. Open *Scan carefully* and tick **Keep this scan's photos**.
3. Press **Scan the room** and keep still. *See:* stripes on the wall, a line that says how
   far it is, and at the end how much of the wall the camera saw.
4. Look at the card again. *See:* what it kept, with **Read this scan again** and **Delete
   the photos**. Press **Read this scan again**. *See:* the same result within seconds, and
   no stripes on the wall.
5. Open **Design**. Click the first surface, then `Shift`+click two more. Open the *Fit to
   scan* menu in the inspector and press **Fit all to scan**. *See:* each surface moves onto
   the real edges, and a line says how many moved, how many were already fitted and how many
   could not be.
6. Press `Ctrl+Z` once. *See:* all of them are back where they were.
7. Press `Ctrl+Y`. Go to the wall and look at each edge from close by.

## What good looks like

- One press scans the room, and the card always says what is happening and how long is left.
- **Read this scan again** never lights the wall.
- **Fit all to scan** moves only the surfaces you chose, says honestly which it could not
  fit, and is one step to undo.
- Each fitted edge is within a finger's width of the real edge on the wall.

## What a fail looks like, and what to note

- A scan that ends without saying why, or picks the camera that sees less.
- A surface fitted onto the wrong thing, or a line that says "fitted" for an edge that is
  plainly off.
- Note: a photo of the wall with the surfaces on, the card's words, the line after **Fit all
  to scan**, the scan's folder (the card says where the photos are kept), and the newest log
  in `%LOCALAPPDATA%\lumap\logs`.

## Edge cases to poke

- Walk through the picture during the scan (see also the sheet
  `a-person-walks-through-a-scan`).
- Choose a surface that is on bare wall, with no edge near it: it is counted as *could not*,
  and does not move.
- Press **Delete the photos**, then look for **Read this scan again**: it is gone, and the
  scan's result stays.
- Unplug the camera in the middle of the scan.
- Scan with the room's light on.

## Back to normal

- `Ctrl+Z` if you do not want the fit. **Delete the photos** if you do not want them kept
  (they are large). Untick **Keep this scan's photos**.

## Where this stands

- New sheet, written from the app's words and the guide; nobody has tried it on the rig.
- Open to-do near it: `depth-from-one-scan`.
