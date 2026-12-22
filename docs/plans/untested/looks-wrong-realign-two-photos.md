# Re-align in "It looks wrong" tries two photos first

Written 2026-12-22. Not built, not run.

## Files changed

- `crates/lumap-app/src/editor/put_back.rs`: `ask_realign`, `scanning_again`; `ask_put_back` returns
  the projectors it was asked for; `tick_put_back` starts the scan after the last put-back
  (its old body is `move_put_back_on`).
- `crates/lumap-app/src/editor/panels/mod.rs`: `Actions::realign`.
- `crates/lumap-app/src/editor/panels/looks_wrong.rs`: both realign fixes set it.
- `crates/lumap-app/src/editor/live_gamepad.rs`: `run_lab_check_actions` carries it out.
- Tests: `put_back_tests.rs`, `ui_tests/looks_wrong_tests.rs`.
- Docs: `docs/rig/alignment.md`, `docs/adr/0009-bumped-put-it-back.md` (decision 11),
  `docs/reference/troubleshooting.md`. The site pages need `cargo xtask docs`.
- To-dos: this one rewritten to what is left; `fit-one-moved-surface-from-two-photos` added.

## Tests written

- `realign_scans_only_after_two_photos_that_could_not_tell_and_never_in_show_mode` and
  `realign_that_two_photos_answer_never_scans`:
  `cargo nextest run -p lumap-app put_back_tests::realign`
- `realign_in_it_looks_wrong_asks_for_the_two_photo_put_back_not_a_scan`:
  `cargo nextest run -p lumap-app looks_wrong_tests`

No test covers the camera-free route (`CameraFreeFix::Readiness(Fix::Realign)`), two projectors that
both got "scan again", or *ObjectMoved* asked for by Re-align.

## To check by hand in the app

- *It looks wrong*, *Slid off*, **Re-align**: dots, not stripes; the window closes.
- Cover the camera's view of the wall and do it again: the reason is said (a toast, 4 seconds), then
  the scan sheet opens with **Stop scanning**, and the reason can still be read when it does.

## To check on the real rig

- `tryout/bump-the-projector-and-put-it-back.md`, starting from *It looks wrong*.
- With somebody standing in the light: the scan's stripes follow the two photos by themselves. The
  same press started that scan at once before; is a few seconds' warning enough?

## Least sure of

- That a person over most of the picture gives the verdict *ScanAgain*. The existing tests with the
  same box only assert "nothing changed"; the new one needs *ScanAgain*. The camera-move code is
  being changed by `put-back-names-a-moved-cabinet`.
- That `start_scan` gets past its checks in the put-back test's app (fake camera, demo project, no
  file). Read, not run.
- That three frames after the click in the UI test leave the put-back busy, or ended with a sentence
  that names "left".
- Two or more projectors told to scan again start one scan of every scanned projector (a scan takes
  one or all), so one just put back is scanned too.

## Left on the to-do

- The scan panel's Re-align, in a file the second crew holds:
  `crates/lumap-app/src/editor/panels/scan/done.rs`, `fn drift`, replace
  `actions.scan = Some((Kind::Realign, None));` with `actions.realign = true;`.
- The refit of one moved surface: `fit-one-moved-surface-from-two-photos`.

## Changelog line

*Re-align* in *It looks wrong* puts a bumped projector's picture back from two photos, and scans only when they cannot tell, saying why first.

## Second reading

Read against the source on 2026-12-22. Nothing built or run except rustfmt, `todo.py check` and
`check_site.py`, all clean.

**Never written-first.** A scan can now light the wall by itself some time after the press, also
when the verdict was "somebody is in the way". That is light and people: it must be built and its
tests must pass before it lands.

Checked, by reading:

- Names, signatures, visibility, borrows, the partial move of `report.photo`, `trim_end_matches`
  with an array, `Actions { .. }` from `put_back.rs`, every caller of `ask_put_back`: no compile
  or clippy error found.
- Show mode: no scan starts. Three guards: `finish_put_back`, `tick_put_back`, and `start_scan`
  itself (`scan_refused`). There is no other "audience" flag; `CameraRole::AudienceView` is a
  camera. A show that runs outside show mode does not stop it, as before.
- Blackout during the photos, the solve or a second projector's put-back clears the queue and
  `to_scan`; `start_scan` refuses under Blackout too.
- Another put-back pending: the scan waits until `busy()` is false.
- `live_gamepad.rs` holds `run_lab_check_actions`, where `Actions::put_back` is carried out already.
  The three lines are panel plumbing, not a gamepad or a live key.
- `panels/mod.rs`: two added lines, nothing else. The file is now 999 lines of the 1000 allowed: the
  next change that adds two lines to it fails the length gate.

To change before the lane:

1. **The scan can come long after the press.** With the wall taken (Place by light up, a scan's review
   open) the put-back waits with no limit, and `scan_if_unsure` waits with it. When the wall is free,
   dots and then a scan start with nobody expecting them, and nothing on screen cancels the wait.
   Before, a press during an open review was refused at once. Blackout pressed and lifted during
   the wait does not drop it either: `move_put_back_on` calls `refused` only when a put-back is
   under way. Smallest answer: clear `scan_if_unsure` in the waiting branch of `start_put_back`, so
   that a put-back that had to wait only says to scan again.
2. **Show mode or Blackout in between does not withdraw the scan for good.** Show mode is looked at only
   when the verdict comes and when the scan starts: entered and left during the photos (no cue
   running), the scan still follows. Clear `scan_if_unsure` and `to_scan` on any frame in show mode
   or under Blackout.
3. **The warning is short, not "a few seconds before".** The sentence and the scan's start are in the same
   frame. The scan sheet with **Stop scanning** opens then, the wall goes black, and the first bright
   pattern waits for `WARM_UP` (2.5 s). When the camera has not been proved to see the wall, a sight
   check lights it first, and its window has its own stop. For somebody in the light the sentence reads
   "step out of the picture and check again. Scanning again", which contradicts itself. Whether
   2.5 s is enough is for a person at the rig; offering *Scan again* as a button, as the go-live
   line does, needs no such answer.

Tests that must exist (in `put_back_tests.rs`, all with the person box, all ending in
`app.scan.is_none()`):

- Re-align while `scan_pattern` is somebody else's; free the wall; run to the end.
- Re-align, Blackout on while its dots are up and off again, then many ticks; and the same with
  Blackout on and off while it still waits for the wall.
- Re-align, `show_mode` on during the photos and off again before the verdict.
- And one where the scan does start: no pattern but black is on the wall for the first two seconds, and
  `cancel_scan` ends it with `scan_pattern` none.

The tests written:

- `realign_scans_only_after_...`: holds by reading. `ui_tests::app` turns `prove_camera` off, so the scan
  starts at once; the scan folder is not reached. It is not brittle to the camera-move logic: the
  box hides about 63 % of the picture, so a camera error, an untrusted camera and too few spots
  (under half) are all `ScanAgain`. It breaks only if `put-back-names-a-moved-cabinet` lowers
  `min_spot_fraction` or gives "blocked" a verdict of its own. That branch had no commit yet.
- `realign_that_two_photos_answer_never_scans`: also passes if nothing were routed; it guards the good path.
- `realign_in_it_looks_wrong_...`: fails without the change. It covers the *Slid off* route only, not
  `CameraFreeFix::Readiness(Fix::Realign)`.

For the lane to watch: with one projector told to scan again the scan is asked for by name, and
`start_scan` does not leave out a named projector that is on no display (asked for all, it does).
With two, all scanned projectors are scanned again, one just put back included. The site pages need
`cargo xtask docs`.

Verdict: send back (a scan can start by itself long after the press; points 1 and 2 and their tests)
