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

## Second reading of the rework

Read against the source on 2026-12-22, the whole branch and not only the rework. Nothing built or run
except rustfmt and `todo.py check`, both clean.

**Never written-first.** This is light and people. It must be built and its tests must pass, together
with all of `sees_tests` and `scan_first_tests`, before it lands.

**No scan is carried after Re-align.** `scan_if_unsure`, `to_scan` and `scanning_again` are in no source
file. The branch sets `Actions::scan` in one new place, `looks_wrong::window`, inside
`if scan_again`, which is a local that only the button's `clicked()` makes true in that frame.
What outlives a frame is `PutBack::scan_again` and its copy in `LooksWrongState`: a projector and a
sentence. Their only readers are that card and the go-live line, and both need a press.
`put_back.rs` calls neither `start_scan` nor `scan_waits`, and `Sight::then` is set only in
`scan_waits` and in the answers to its own question.

**The first reading's three problems**

1. A scan long after the press: closed. `ask_realign` refuses before anything is queued. Tests:
   `realign_is_refused_while_something_else_has_the_wall_and_never_waits` (fails if it queued: `busy()`
   would be true) and `realign_is_refused_while_a_review_waits_and_leaves_it_open`. Close-up checks
   are refused too, through `scan_running`.
2. Show mode or Blackout in between: closed, as nothing is left to withdraw. Test:
   `realign_interrupted_by_blackout_or_show_mode_starts_nothing_later`.
3. No fair warning: closed. The scan needs a press, under a line that says to step out of the light.
   Test: `only_scan_again_starts_the_scan_after_a_realign_that_could_not_tell`.

**The four tests asked for**

- Wall held, then freed: there, but it ends at the refusal, as there is no "run to the end" any more.
- Blackout during the dots: there. Blackout while it waits for the wall: no such wait exists.
- Show mode on and off during the photos: there.
- A scan that starts, two dark seconds, then `cancel_scan`: not there, and no longer needed: the scan
  is now an ordinary pressed scan.

`nothing_starts` ticks only the put-back, so by itself it could not see a scan started elsewhere in a
frame. The window test runs whole frames and covers that.

**`scan_waits`, which every scan button goes through.** The change only refuses more. It adds one case,
Blackout, that returns false; both callers (`run_scan_action`, and the answer *It looks at the wall
now*) then call `start_scan`, which always returns an error under Blackout (`scan_refused`). Without
Blackout every line is as before. `sees.rs` is on no other crew's list. The unchanged paths are
covered by `a_scan_checks_the_camera_first_and_can_be_told_not_to`,
`a_camera_that_watches_the_room_is_never_scanned_with_by_mistake`,
`a_camera_that_sees_nothing_stops_the_scan_until_somebody_decides` (`sees_tests`), and
`a_scan_picks_the_camera_that_sees_the_light_largest_and_says_why`,
`a_camera_somebody_chose_stays_the_one_for_the_scan` and `a_scan_starts_with_one_click_from_the_studio`
(`scan_first_tests`). The Blackout case is covered by the window test only.

**The queued scan said to remain is not there.** "Least sure of" says that a scan behind its camera check
can go on after a Blackout pressed and lifted during the check. By reading, it cannot: `Check::tick`
(`lumap-session/src/sighting.rs`) ends on the first frame under Blackout; in that same frame
`tick_sight` takes `Sight::then` and `go_on` calls `start_scan`, which refuses. If a projector was
already found unseen, the question opens instead and only its button goes on. Only a Blackout on and
off again between two frames is missed. Nothing to fix and no to-do; no test said so, so this reading
adds `sees_tests::blackout_during_the_check_drops_the_scan_that_waited_for_it`.
If that test fails, this paragraph is wrong and the branch must not land.

**The window after a repair.** Nothing false: `put_back_settled` clears the position, drift and *Scan
again* lines of that projector, and the window goes on to its next explanation. Three things read less
well than they should; none of them lights the wall:

- It does not say that the picture was put back. Only the toast and the status line do.
- The same when the photos fail (no camera picture, a scan that went away) or a new *Re-align* is
  refused: the answer is in the toast, and the window may still show the sentence of an older try.
- `attempt` is kept, so after *That did not help* the shorter list may open on its second line.

**Also checked.** Borrows in `window`, visibility, the test helpers, `Actions` and `LooksWrongState` literals
(both `Default`): no compile or clippy error found. `panels/mod.rs` is 999 lines. No held file is
edited; `panels/scan/done.rs` still sets `actions.scan` itself, on a press, and needs nothing here.

**For the lane to watch, in order of risk**

1. The new `sees_tests` test and the window test: both are the proof that a press is needed.
2. In the window test `query_by_label("Scan again")` fails if two are on screen (the readiness line can
   offer one when a scan does not fit its camera). By reading there is one.
3. With two projectors, the second one's dots (not a scan) wait if something takes the wall in between,
   as *Put it back* always did. No test.
4. The site pages need `cargo xtask docs`.

Verdict: ready for the lane, with doubts (light and people: build and run the tests before it lands; the window does not itself say that a repair worked)

## Proved by the lane

On the fourth crew's integration branch, merged on top of the pull request's tip 8eff8319 and the crew's first eleven changes, built on Linux.

- Stands at: tests pass.
- `cargo nextest run --workspace --all-features --no-fail-fast` on the merged tree: 6353 tests run: 6314 passed (1 slow), 39 failed, 16 skipped; 37 of the 39 are on the list of failures of the untouched tip, the other two (a beam test once under load, the source inspector's pattern test) passed when run again alone and each has a to-do. `cargo clippy --workspace --all-targets --all-features -- -D warnings`: finished, no warning, after the lane's two small fixes. `blackout_during_the_check_drops_the_scan_that_waited_for_it`: PASS.
- Formatting, file lengths and the website's docs check pass on the same tree.
- Not done here: the Windows and macOS builds, and everything under "To check by hand" and "To check on the real rig".
