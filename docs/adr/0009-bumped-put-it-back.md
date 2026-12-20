# 0009: A bumped projector is put back from two photos of guard dots

- **Status:** Accepted
- **Date:** 2026-12-20
- **Related todo / PR:** `bumped-put-it-back` / PR #56

## Context

A projector that is knocked moves every pixel it throws. Before this change the person had
three ways back, all poor: scan the room again (half a minute of stripes, longer by day), the
drift check (18 photos, and it only reports), or the moved-projector bar of Projector Follow,
whose *Re-fit* slid every surface by one sideways offset in projector pixels. A slide cannot
undo a turn or a zoom, and the bar's *Redesign* fallback replaced curved Bezier meshes with
four-corner quads. Up to 12 projector pixels could pass unnoticed.

The engine for a better answer already existed in `lumap-vision::realign` (guard spots, the
complementary dot patterns, the dot matcher, an ECC homography for the camera and a RANSAC
homography for the projector, and the "what moved" verdict) and in
`lumap-session::follow::realign` (the refit that keeps meshes, in one undo step), with tests on
single drawn rooms. Nothing in the app called it, and no scan kept guard spots.

## Decision

1. **Guard spots are kept with the scan.** `ScanData::build` chooses 24 well-read, matte,
   spread-out spots (`lumap_session::scan::guard_spots::choose`) and writes them in
   `scan.toml` as `[[guards]]` (`ScanInfo::guards`, `#[serde(default)]`, so no schema bump: an
   older scan loads with none). Every scan made again from a map (a repair, a restore) chooses
   its own.
2. **A scan without spots loses nothing.** `spots_for_check` chooses them at the moment of the
   check from the scan's own white and black photos and map, by the same rule; kept spots that
   no longer agree with their map (fewer than three in four within two camera pixels' worth)
   are chosen again the same way. `guard_spots_for_put_back` tags each spot with the anchored
   surface it falls in and tops a surface up to four spots (two on a small one), so that one
   object moving alone can be told from the projector moving.
3. **The check is two photos.** The projector shows the dots bright on mid grey, then dark on
   mid grey (`dot_patterns`), and the camera takes a steady median photo of each through the
   same `Taker` every check uses (`lab/photo.rs`). The mid grey keeps a phone's auto exposure
   still; the mean of the two photos is the room without dots, for the camera's ECC.
4. **Off the draw thread.** `follow::solve_put_back` (the solve, and for a repair the scan
   rebuilt where things are now, seconds at 1080p) needs no editor and runs on its own thread;
   `follow::apply_put_back` (moving the surfaces, swapping the scan) is quick and runs on the
   editor's thread. The scan is checked to be the same one before anything is applied.
5. **What changes, and when nothing does.** The engine's verdict decides: *Unchanged* (under
   one camera pixel), *Repaired* (camera moved: the scan is carried; projector moved: one
   homography for every surface, every corner and control point, so meshes stay curved),
   *ObjectMoved* (nothing changes; the surface is named) or *ScanAgain* with the reason (fewer
   than half the dots read, a fit worse than 2.5 camera pixels, or a fit that does not improve
   the error by 10 %). Only *Repaired* moves anything, always as one undo step called *Put the
   picture back* (`Editor::edit_repair`).
6. **Only when asked.** `editor/put_back.rs` starts only from a person: *Put it back* on the
   moved-projector bar (whose copy is now "The projector was bumped. Put the picture back?"),
   beside last night's note when its position check found a move, the go-live sheet's
   *Re-align* (which used to start a full Realign scan), the live screen, and the phone remote
   (`POST /api/put-back`, Full and Show links only). It never starts under Blackout (the dots
   are light) or while a show runs (the surfaces cannot move then, and the dots would cut into
   it), and it gives the wall back at once if either comes in the middle. The position checks
   that run by themselves (last night's, the go-live sheet's) still only report; their report
   offers *Put it back*.
7. **Disk and undo stay in step.** After a repair the carried scan is written to its folder on
   a thread and a show with a file is saved, so that the scan and the surfaces still agree when
   the show opens again; otherwise the next check would move the surfaces a second time. Undo
   of the one step puts the replaced scan back (rebuilt from the backup on a thread), Redo the
   carried one.

## Alternatives Considered

- **Keep the flat slide.** One sideways offset cannot follow a turn or a zoom; rejected.
  `follow::refit_from_alert` stays in the session for its tests but the bar no longer calls it.
  The small automatic slide of Projector Follow (`evaluate_slide`, 2 to 20 px) is unchanged: it
  moves every control point, so it keeps meshes too.
- **Repair by itself when a show opens or at Go live.** The task asked for the check to run
  then. Lighting dots and moving every surface without the person present breaks the rule that
  opening a show never flashes the wall, so the automatic position checks report and the repair
  waits for one press.
- **White and black photos only** (`realign_from_white_black`). Two plain photos give the
  footprint's corners, not where each part of the picture landed, and cannot tell an object
  from the projector; kept as the engine's fallback, not used by the app.
- **A new scan.toml version.** Optional fields with serde defaults load in every older scan, so
  no `migrate` step was needed.

## Consequences

- A knock is two photos and a few seconds instead of a scan, and curved surfaces survive it.
- Statistical claims are tested on drawn rooms with fixed seeds (`realign/rates_tests.rs`):
  "what moved" named right in at least 19 of 20 rooms in each of two runs, and no false alarm in
  200 unmoved rooms under changed daylight. They are drawn rooms; only a real bump on the rig
  closes the try-out card `tryout/bump-the-projector-and-put-it-back.md`.
- An object pulled out from the wall is seen only through its dots' parallax: the drawn rooms
  put the projector and the camera a metre apart and pull the cabinet 30 to 45 cm out. A thing
  slid along the wall moves no dot and is not seen.
- Saving the show after a repair writes any other unsaved edits too; the status line says the
  picture was put back, and Undo takes the step back.
- Invariants: the repair is one undo step; *ScanAgain* changes nothing; the scan on disk is
  rewritten only after the surfaces moved.
