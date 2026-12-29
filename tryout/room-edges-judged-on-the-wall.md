---
id: room-edges-judged-on-the-wall
title: Light on the room's edges - judge each lit edge against the real wall
status: untested
priority: 2
area: scan
gear: [projector, webcam]
session: camera-and-scan
todos: [room-edges-judged-on-the-wall]
added: 2026-12-29
last_tested: ""
---

Takes about 15 minutes. Do not look into the projector's lens when you go to the wall.

## Setup

- A scanned real room with shelves, a doorway, a cabinet, or a frame, plus at least one flat
  painted edge or shadow so false positives can be judged. The camera has not moved since.
- The projector's window open. Open **Design**, then the **Library** tab, and scroll to
  **Light on the room's edges**.

## Steps to try

1. Record how many edges lumap says look good lit (up to `SURE = 6` in
   `crates/lumap-vision/src/room_features/mod.rs`), and how many extra entries sit behind the
   more-edges toggle (up to `MORE = 10`).
2. Press **All on** so every sure edge is lit on the wall.
3. Photograph the lit wall through the camera without moving it.
4. For each lit edge on the wall, mark:
   - Real edge (step or fold in the room) or false edge (paint, pattern, shadow, or blank wall).
   - How far the lit strip misses each end of the real edge (in projector pixels or cm).
   - Its id and reason from the list (`StandsOut`, `FacesMeet`, etc.).
5. Open the extra (less-sure) edges one by one, photograph any real edge that should have been
   offered first, and note any that are clearly clutter or paint.
6. Press **All off** when finished.

## What good looks like

- All or nearly all offered edges (`SURE = 6`) lie on real shelves, frames, doors, or corners,
  with zero doubled edges on a single doorpost.
- Both ends of each lit strip stop near the real ends of the edge (comparable to the drawn-room
  result of 3 to 19 px at 1920 px wide, worst case 43 px).
- Paint lines and lamp shadows stay out of the sure list.

## What to record back in `docs/plans/one-scan.md`

- Real-room count table: offered (`SURE`), real edges lit, false edges lit, missed real edges,
  and median / worst end error at projector resolution.
- Decision for `STEP` (`3.2` in `crates/lumap-vision/src/room_features/evidence.rs`) and
  `SURE` (`6`) / `MORE` (`10`) in `crates/lumap-vision/src/room_features/mod.rs`: kept as-is,
  or adjusted with the photo evidence.

## Back to normal

- Press **All off** in **Light on the room's edges**.

## Edge cases to poke

- Shine a desk lamp to cast a sharp shadow across a flat wall: the shadow should stay out of the sure edges list.
- Include a dark picture frame or painted stripe flush with the wall: confirm it is not promoted over a real shelf.
- Scan with the projector tilted slightly and confirm both ends of each lit strip still meet the real corners.

## Where this stands

- New sheet, created because `room-edges-judged-on-the-wall` requires physical counts on a real
  wall before changing `STEP`, `SURE`, or `MORE`.
- Drawn-room baseline is already guarded by `real_edges_are_found_with_both_ends_and_nothing_is_invented`
  in `crates/lumap-vision/src/room_features/tests.rs`.
