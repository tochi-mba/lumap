---
id: proof-sheet-on-the-real-wall
title: Proof sheet - Show me how it looks photographs each cue and names the worst surface first
status: untested
priority: 2
area: show
gear: [projector, webcam]
session: camera-and-scan
todos: []
added: 2026-12-20
last_tested: ""
---

Takes about 25 minutes. The wall steps through every cue by itself: if a cue flashes, it
flashes here too. Do not look into the projector's lens.

## Setup

- A scanned room with at least three mapped surfaces on the real projector, and a show with two
  or more cues. Save it first.
- The camera that made the scan still in place and sending pictures; the room dark enough for
  a scan.
- The projector's window open (the button says *open a projector first* otherwise). Not live.
- A sheet of card to cover part of the projector's light.

## Steps to try

1. Open **Perform** (key `5`), press **Show me how it looks**, and stay out of the camera's
   view. *See:* the wall goes through the cues one by one and waits at each.
2. Watch a cue with a long fade. *See:* the fade finishes before the wall moves on.
3. Read the **Proof sheet** card when it appears. *See:* the surfaces listed worst first, each
   with its mark and what to do about it.
4. Open the saved picture, `proof-<time>.png` in the folder `proof`, and compare "meant" with
   "camera saw" for each scene.
5. In **Design** drag one surface's corner about 12 pixels off its real edge. Go back to
   Perform and press **Show me how it looks** again.
6. Put the corner back (`Ctrl+Z`). Hold the card in front of the part of the lens that lights
   one surface, and run it again.
7. Run it once more while you stand in the camera's view, and step out after about 10 seconds.
   *See:* the status line says *Someone is in view - waiting up to 20 s for a clear view.*

## What good looks like

- No photo is taken in the middle of a fade; each scene's photo shows the cue it names.
- Step 5: the moved surface comes first, marked off its edge, with a fix that moves it back.
- Step 6: the covered surface comes first, as nothing arrived, with a closer scan as its fix.
- Step 7: the photo is taken once you are out, without you in it.
- With the Co-Pilot's photo permission off, the sheet stays on this computer, and says so.

## What a fail looks like, and what to note

- A photo of a half-faded cue, or of the wrong cue.
- A good surface named before the moved or the covered one.
- The show left on another cue than it was on, or changed.
- Note: the `proof-<time>.png`, a phone photo of the wall for the same cue, the words on the
  card, the status line, and the newest log in `%LOCALAPPDATA%\lumap\logs`.

## Edge cases to poke

- Stay in view for longer than 20 seconds: it takes the photo anyway and says the person stayed
  in view.
- A show with no scan: photos only, without marks, and no failure.
- Daylight on the wall: check whether surfaces are wrongly marked too dim or too bright.
- Press it while a show runs live: it refuses with a plain sentence.
- Press **Blackout**, or `Escape`, while it steps through the cues.

## Back to normal

- Press *Dismiss* on the card. Check the cue list is on the cue you left it on. Take the card
  away from the lens.

## Where this stands

- The to-do this sheet named when it was written, `proof-sheet`, is not in `todo/` now; the
  feature is in the app. An open to-do near it: `the-proof-pass`.
