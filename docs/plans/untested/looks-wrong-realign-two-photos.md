# Re-align in "It looks wrong" tries two photos first

Written 2026-12-22. Not built, not run.

## Files changed

- `crates/lumap-app/src/editor/put_back.rs`: `ask_realign`; what a put-back that could not tell said is
  kept with it (`scan_again_said`); `tick_put_back` tells the window each frame (its old body is
  `move_put_back_on`).
- `crates/lumap-app/src/editor/panels/looks_wrong.rs`: both realign fixes set `Actions::realign` and
  leave the window open; `scan_again_card`.
- `crates/lumap-app/src/editor/panels/mod.rs`: `Actions::realign`.
- `crates/lumap-app/src/editor/live_gamepad.rs`: `run_lab_check_actions` carries it out.
- `crates/lumap-app/src/editor/sees.rs`: `scan_waits` leaves a scan asked for under Blackout to
  `start_scan`, which refuses it.
- Tests: `put_back_tests.rs`, `ui_tests/looks_wrong_tests.rs`, `ui_tests/scan_again_tests.rs`.
- Docs: `docs/rig/alignment.md`, `docs/adr/0009-bumped-put-it-back.md` (decision 11),
  `docs/reference/troubleshooting.md`. The site pages need `cargo xtask docs`.
- To-dos: this one rewritten to what is left; `fit-one-moved-surface-from-two-photos` added.

## Tests written

`cargo nextest run -p lumap-app realign` runs them all:

- `put_back_tests::realign_that_could_not_tell_offers_the_scan_and_starts_none`
- `put_back_tests::realign_interrupted_by_blackout_or_show_mode_starts_nothing_later`
- `put_back_tests::realign_is_refused_while_something_else_has_the_wall_and_never_waits`
- `put_back_tests::realign_that_two_photos_answer_never_scans`
- `scan_again_tests::realign_is_refused_while_a_review_waits_and_leaves_it_open`
- `looks_wrong_tests::realign_in_it_looks_wrong_asks_for_the_two_photo_put_back_not_a_scan`

And `cargo nextest run -p lumap-app only_scan_again_starts_the_scan`:

- `put_back_tests::only_scan_again_starts_the_scan_after_a_realign_that_could_not_tell` (whole frames
  of the real window, its button clicked)

Run `sees_tests` and `scan_first_tests` too: `scan_waits` changed. No test covers the camera-free route
(`CameraFreeFix::Readiness(Fix::Realign)`), two projectors that both could not tell, or *ObjectMoved*
asked for by Re-align.

## To check by hand in the app

- *It looks wrong*, *Slid off*, **Re-align**: dots, not stripes; the window says to wait.
- Cover the camera's view of the wall and do it again: the window says why and has **Scan again**.
  Leave it for minutes: nothing goes on the wall. Press it: the scan sheet opens.
- With Place by light up, **Re-align** says what has the wall. Close Place by light: no dots.
- After a repair the window stays open on its next explanation: does that read right?

## To check on the real rig

- `tryout/bump-the-projector-and-put-it-back.md`, starting from *It looks wrong*.
- With somebody standing in the light: no pattern after the two photos until **Scan again** is pressed.

## Least sure of

- That the person box gives the verdict *ScanAgain* and not another that changes nothing
  (`put-back-names-a-moved-cabinet` changes that code). The tests need any verdict that could not tell.
- That the scan in the window test is still the same `Arc` after whole frames
  (`ScanStore::sync` keeps one whose folder the show names): if it is made again, the offer goes.
- That `start_scan` gets past its checks in that test's app (fake camera, a projector on no display).
  Read, not run.
- *Scan again* here is the Realign scan of that projector, as *Re-align* always was; the go-live
  line's *Scan again* is a full scan of every projector.
- Two or more projectors that could not tell are scanned by one scan of every scanned projector.
- With two projectors, the second one's dots still wait if something takes the wall between the two.
- A scan that was pressed for and is behind its camera check can still go on after a Blackout pressed
  and lifted during that check, as for every scan button. Not changed here.

## Left on the to-do

- The scan panel's Re-align, in a file the second crew holds:
  `crates/lumap-app/src/editor/panels/scan/done.rs`, `fn drift`, replace
  `actions.scan = Some((Kind::Realign, None));` with `actions.realign = true;`. `ask_realign` opens
  *It looks wrong* for the answer.
- The refit of one moved surface: `fit-one-moved-surface-from-two-photos`.

## Changelog line

*Re-align* in *It looks wrong* puts a bumped projector's picture back from two photos; when they cannot tell it says why and offers *Scan again*, and no scan starts until you press it.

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

## Rework after the second reading

Written 2026-12-22, not built or run. The second reading above is about the version before this.
The lead decided: lumap never goes on to a scan by itself.

- `scan_if_unsure`, `to_scan`, `scanning_again` and the scan started from `tick_put_back` are gone.
  What is kept is what the last put-back said, and only *Scan again* in *It looks wrong* reads it.
- That button sends the same action every scan button sends, so `start_scan` refuses it in show mode
  and under Blackout (points 1 and 2). `scan_waits` came first and would have kept a scan pressed for
  under Blackout behind the camera check; it no longer does.
- *Re-align* is refused at once while something else has the wall or a put-back is busy.
- The message is the put-back's own sentence; nothing in it says that a scan follows (point 3).
- The window stays open after **Re-align**, because the answer and the button come in it.
- `ask_put_back` returns nothing again, as before the change.

Tests changed to the new rule:

- `realign_scans_only_after_two_photos_that_could_not_tell_and_never_in_show_mode` demanded a scan
  that started by itself. It is now `realign_that_could_not_tell_offers_the_scan_and_starts_none`;
  that the scan is a Realign of that projector is checked after the press in the window test.
- `realign_in_it_looks_wrong_asks_for_the_two_photo_put_back_not_a_scan` said that the window closes;
  it now says that it stays open.

This is light and people: build it, run its tests and have it read again before it lands.
