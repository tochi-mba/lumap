# 0009: A bumped projector is put back from two photos of guard dots

- **Status:** Accepted
- **Date:** 2026-12-20 (updated 2026-12-20: undo by the history, saving, the wall while asked; 2026-12-22: the room votes on the camera's move)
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
   still; the mean of the two photos is the room without dots, for the camera's ECC, which
   compares it with the mean of the scan's white and black photos (like with like: the black
   photo alone lacks the projector's light), away from the edges of the projector's light (its
   footprint, the shadows things cast), which move with the projector and with things, not
   with the camera.
4. **Off the draw thread.** `follow::solve_put_back` (the solve, and for a repair the scan
   rebuilt where things are now, seconds at 1080p) needs no editor and runs on its own thread;
   `follow::apply_put_back` (moving the surfaces, swapping the scan) is quick and runs on the
   editor's thread. The scan is checked to be the same one before anything is applied.
5. **What changes, and when nothing does.** The engine's verdict decides: `Unchanged` (under
   one camera pixel), `Repaired` (camera moved: the scan is carried; projector moved: one
   homography for every surface, every corner and control point, so meshes stay curved),
   `ObjectMoved` (nothing changes; the surface is named) or `ScanAgain` with the reason (the
   room now does not match the scan's photos, as with somebody in most of the picture; fewer
   than half the dots read; a fit worse than 2.5 camera pixels; or a fit that does not improve
   the error by 10 %; a camera move of a camera pixel or more measured with an ECC correlation under 0.75, or a
   camera's measure that only part of the room agrees with, when the dots do not show a thing that moved; or a projector move no knock
   gives: a corner moved by more than 15 % of the picture's width, the area changed by more
   than 15 % or a side by more than 8 %). A fit that moves neither the projector nor the camera
   by a camera pixel is `Unchanged`, whatever dots it left out. The projector counts as still
   when the dots, the camera's move taken out, sit within one camera pixel (root mean square)
   of where the scan saw them: the corners of a homography fitted to that leftover stretch the
   camera measure's own error out to the picture's corners and are not a projector move, so a
   knocked camera is `Repaired` as the camera and the projector is left alone. A thing that
   moved is read before any projector fit: when at least half the dots (and six) sit within a
   camera pixel of where the scan saw them and the dots that moved are mostly a named
   surface's, the verdict is `ObjectMoved`, so a homography fitted to the still dots and part
   of the moved ones is never taken for a projector move. Still dots in three corners are not
   proof on their own, though: a projector whose one corner moved (its four-corner keystone
   nudged) keeps the other three, so before a surface is named, one homography a bump gives is
   fitted to all the dots, and when it puts 85 % of them within a camera pixel, and with them
   more than half of the ones that moved, it is the projector or the camera, not the thing. On
   the rates bench a pulled cabinet leaves 13 to 16 of 21 dots still (62 to 76 %) and moves
   its own by parallax in the middle of the picture, which no single homography gives, so it
   is still named. A thing pulled out drags the
   camera's ECC with it (the room's photo correlates at about 0.6 with the scan's, against
   0.98 for a knocked camera): a move of a camera pixel or more measured
   under 0.75 is not believed; the camera is taken as still, and from that only `Unchanged` or
   `ObjectMoved` may follow, never a repair. A thing that moved by less (5 to 30 cm) drags the
   measure by several camera pixels too, at correlations of 0.75 to 0.95, so the whole
   picture's correlation is not enough: a camera move of a camera pixel or more is believed
   only when at least three in four of the picture's tiles (eight across), each asked on its
   own, match better with it than where the scan saw them (`realign/room_vote.rs`). A knocked
   camera moves the whole room and wins nearly all of them; a moved cabinet wins at most two in
   three on the drawn rooms with a cabinet of 0.55 by 0.80 m. A pulled cabinet can also leave the
   measure under a camera pixel, which looks like a still camera, with a correlation under 0.75.
   A dim or plain room scores as low with nothing moved, and a bumped projector there has to be
   put back, so the correlation alone does not refuse it. Two things do: the tiles, asked in the
   same way (including an unchanged-wall veto: when a candidate camera move of a pixel or more
   wins three in four tiles, two or more tiles that strongly match the scan in place still veto
   it, guarding against wide moved objects), or dots that show that the projector stayed (the
   still dots above, with no one move that explains the rest) when the fit would move the
   projector all the same, checked at any camera correlation (not only below 0.75). The
   white-and-black fallback (`realign_from_white_black`) has no guard dots, so it also refuses
   a projector repair whenever camera correlation is below 0.75. Only a scan whose photos have too little texture
   to measure the camera at all (a bare wall) has the camera taken as still. Only `Repaired` moves anything, always as one undo step called *Put the
   picture back* (`Editor::edit_repair`).
   The measured camera move and ECC correlation score are logged by `editor/put_back.rs` and
   reported by `/lab/projector_check` (`ecc_shift_px`, `ecc_score`).
6. **Only when asked.** `editor/put_back.rs` starts only from a person: *Put it back* on the
   moved-projector bar (whose copy is now "The projector was bumped. Put the picture back?"),
   beside last night's note when its position check found a move, the go-live sheet's
   *Re-align* (which used to start a full Realign scan), the live screen, and the phone remote
   (`POST /api/put-back`, Full and Show links only). It never starts under Blackout (the dots
   are light) or while a show runs (the surfaces cannot move then, and the dots would cut into
   it), and it gives the wall back at once if either comes in the middle. The position checks
   that run by themselves (last night's, the go-live sheet's) still only report; their report
   offers *Put it back*.
7. **It has the wall from the ask.** While a put-back is asked for or under way no scan,
   position check, Projector Follow check, alignment check or beacon search starts (they say
   why, or wait), so that nothing else's white is photographed as dots while the camera wakes.
   A put-back that must wait for something else on the wall (a scan, its *Review surface
   positions* sheet, Place by light) says in the status what it waits for, and the
   moved-projector bar stays up until it starts.
8. **Undo follows the history, not the surfaces.** The repair's step is tagged in the undo
   history (`History::tag_top`, `History::tagged`). The scan in place is the carried one while
   that step is done and the very scan it replaced (kept as it was, closeups, light and all)
   while it is undone, whatever other steps are undone or redone around it; a repair that
   changes nothing in the show (a camera move with no anchored surface) records no step. The
   carried scan keeps the scan's direct light and glow, moved with the camera as its white and
   black photos are.
9. **Disk agrees with the show file.** A show with a file and no other unsaved edits is saved
   with the repair and its carried scan written to the folder. Otherwise nothing is saved by
   itself: the message ends "Save to keep it.", and the scan folder is written at the person's
   next save, so a show closed without saving keeps its old file and its old scan together. The
   same goes for the scan an Undo or Redo of the repair brings back. A show with no file writes
   its scan at once (its waiting folder goes with it when it is first saved). One writer a
   folder, the newest write winning, so two writes never mix their files.
10. **The go-live lines follow it.** A put-back that put the picture back, or found it had not
   moved, answers the drift and position lines of that projector; one that could not tell has
   its *Re-align* line offer *Scan again*.
11. **No scan starts by itself.** *Re-align* in *It looks wrong* used to start the Realign scan at
   once. Now it asks for the put-back (`ask_realign`), and a verdict that says to scan again shows
   in that window with *Scan again*, as the go-live line has it. Only that press starts the scan
   (the Realign kind, through `start_scan` and its refusals). Going on to the scan without a press
   was written, never shipped, and rejected: its bright patterns could light the wall, and somebody in front of it,
   long after the press. For the same reason a *Re-align* pressed while something else has the wall
   is refused at once, where *Put it back* waits, and a scan asked for under Blackout is refused
   before the camera check that may come first, so it is not kept for when the Blackout ends.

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
- A moved thing can still win the tiles and be repaired for as a bump: 16 of 986 drawn rooms with
  cabinets 0.4 to 1.6 m wide, nearly all of them over a quarter of the picture (measured in a
  Python port of the bench, 2026-12-22). The unchanged-wall veto in `realign/room_vote.rs` and
  reading `still_projector` at any correlation address those cases in `realign`; re-running the
  wide-cabinet sweep remains a follow-up. Outside `realign`, Projector Follow and the drift check
  call `shift::estimate` (translation NCC), not `shift::ecc_homography`. The only other caller
  of `shift::ecc_homography` is `lumap-session::scan::rematch::match_camera_grays` (for scan
  re-matching), which does not yet run a tile vote. A bumped projector in a dim or plain room is
  refused when noise puts the camera's measure at a camera pixel or more under 0.75.
- A repair of a show with other unsaved edits is not saved by itself; the person saves when they
  choose, and until then the scan folder holds the scan their saved file goes with. The autosave
  (crash recovery) can still hold moved surfaces beside the old scan until that save.
- Invariants: the repair is one undo step; `ScanAgain` changes nothing; the scan in place follows
  the step's place in the history; the scan folder is written only when the show file on disk
  goes with it.
