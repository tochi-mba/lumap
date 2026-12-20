---
id: proof-sheet-on-the-real-wall
title: Proof sheet - Show me how it looks photographs each cue and names the worst surface first
status: untested
priority: 2
area: show
gear: [projector, webcam]
session: camera-and-scan
todos: [proof-sheet]
added: 2026-12-20
last_tested: ""
---

## Setup

- A scanned room with at least three mapped surfaces on the real projector, and a show with two or more cues.
- The camera that made the scan still in place and sending pictures; the room dark enough for a scan.
- Open the projector window (the button says *open a projector first* otherwise).

## Steps to try

1. In **Perform**, press **Show me how it looks** and stay out of the camera's view.
2. Watch it step through the cues: each one should settle (fade done) before the photo is taken.
3. Read the **Proof sheet** card: the surfaces are listed worst first, each with its mark and a fix.
4. Open the saved sheet (`proof/proof-<time>.png` in the lab's output folder) and compare "meant" against "camera saw" for each scene.
5. Nudge one surface's corner about 12 px off its real edge, press **Show me how it looks** again, and check that surface now comes first, marked off its edge, with a fix that moves it back.
6. Cover one surface's light (a sheet of card in front of the lens part that lights it), run it again, and check it comes first as nothing arrived, with a closer scan as its fix.
7. Run it once more while you stand in the camera's view, then step out after about 10 s.

## What good looks like

- No photo is taken mid-fade; each scene's photo shows the cue it names.
- The 12 px surface and the covered surface are both named before the good ones, with the right fix for each.
- While you stand in view the status says *Someone is in view - waiting up to 20 s for a clear view.*; when you step out within 20 s it takes the photo without you in it.
- With Co-Pilot photo permission off, the sheet stays on the computer only (the answer says the photos stayed local).

## Edge cases to poke

- Stay in view for longer than 20 s: it should capture anyway and say the person stayed in view.
- Run it on a show with no scan: it should give photos only, without marks, and not fail.
- Run it with daylight on the wall: check whether surfaces are wrongly marked too dim or too bright.
- Press it while a show is running live: it should refuse with a plain sentence.
