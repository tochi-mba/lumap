# Scan buttons that do what they say: written, not built or run

Written 2026-12-22 without compiling or running anything. What was not written is on the to-do.

## Files changed

- `crates/lumap-app/src/editor/panels/scan/ends.rs` (new), `done.rs`, `mod.rs`: what a drift check
  offers, a scan that failed, a scan that was stopped.
- `panels/scan/preflight.rs`: the camera's recovery box only when the camera ended the scan.
- `panels/looks_wrong_diag.rs`: no *Re-align* there either when the camera moved far.
- `sees.rs`, `live_camera.rs`, `live.rs`: a projector on no display is refused where a person asks
  for a scan. The lab's own scans are as before.
- `panels/steps/camera_scan.rs`, `camera.rs`, `setup.rs`, `setup_checks.rs`: scan buttons are grey
  under Blackout, with the reason.
- `panels/scan/studio.rs`: *Scan* and *Scan the room now* in place of Quick Scan.
- `panels/scan/tape_ui.rs`: a question before kept photos are deleted.
- `crates/lumap-session/src/scan/story.rs`: two setters for tests.
- `docs/rig/scan.md`, `calibration-studio.md`, `controllers.md`, `docs/reference/troubleshooting.md`,
  `docs/STYLE.md`, `docs/terms.json` (the term Quick Scan is gone), `CHANGELOG.md`. Site docs and the
  glossary not regenerated: run `cargo xtask docs`.

## Tests written

- `cargo nextest run -p lumap-app --all-features -E 'test(/scan_buttons_tests/)'`: six tests through
  the UI, one for each case.
- `cargo nextest run -p lumap-app --all-features -E 'test(/a_camera_that_moved_far_is_answered/)'`
- Changed: `cargo nextest run -p lumap-app --all-features -E
  'test(/a_scan_that_failed_blames_the_camera_only/)'`. Its made-up reason was not one a scan gives.
- Changed: `cargo nextest run -p lumap-app --all-features -E
  'test(/the_photos_are_deleted_only_after_a_question/)'`. It pinned the delete on one press.
- Changed set-up, because they scanned a projector that is on no display, which is the fault:
  `cargo nextest run -p lumap-app --all-features -E
  'test(/sees_tests|scan_first_tests|tool_tests|layout_tests|camera_tests|preflight_tests/)'`.
  In `sees_tests`, the check on the camera card now has to light the wall; before, either would do.

## To check by hand in the app

- Drift check with the camera moved: *Scan again* is the bright button and there is no *Re-align*.
- The question about the photos lies over the scan window when it is asked from there.
- The line about a stopped scan wraps in the narrowest window.

## To check on the real rig

- Move the camera, check drift, press *Scan again*: the review shows where the surfaces would go.
- Press Blackout during a scan: the reason shows, and no camera buttons.
- With Windows on Duplicate, *Scan this projector* says to set Extend.

## Least sure of

- A camera failure is told from the others by the words "The camera" in the reason. A new reason
  that starts otherwise would get no camera buttons.
- The labels *Scan* (tab) and the room simulator's *Scan* switch are the same word. They are not on
  screen together in any test.
- The size in the photo question is that of the newest scan's photos; earlier scans' come on top.

## Left on the to-do

Stop keeps the finished projectors, a Stop while decoding, aiming in the session, and *Scan anyway*
when the camera sees nothing.

## Second reading

Read against the source on 2026-12-22 by a reviewer who did not write it. Not built and not run;
only `rustfmt --check` on the changed files.

**Verdict: ready to build. It must be built and its tests run before it lands**, because it
touches two kinds that are never written first: deleting a person's files, and what may light the
wall.

Checked:

- Names, signatures, imports, visibility, borrows and struct literals of what changed; the new
  modules are declared; nothing is left of what was removed; no file is over 1000 lines.
- *Deleting the photos.* `delete_scan_photos` (`editor/scan_tapes.rs`) and `tape::delete` are
  unchanged. The button now opens `ConfirmDelete`, and only its *Delete for good* sends the same
  `Ask::Delete` as before. The keyboard starts on *Keep it*. A live show refuses it twice over.
- *No display.* The refusal is in `run_scan_action` alone, which only the panels' actions reach.
  `start_scan`, the lab, the party, and a scan that waited for the camera check do not pass it.
  Only the words of `start_scan` for "no projector at all is on a display" changed, and the lab
  sees those with one display. A display picked by hand, also the only one, or a custom position
  counts as placed, so a rig with a copied screen can still scan.
- *Blackout.* No line of Blackout changed. The buttons read `project.blackout`, no more.
- *Changed tests, one by one.*
  - `the_photos_are_deleted_only_after_a_question_and_the_scan_stays`: the old one pinned the
    fault (one press deleted). Every old check is still there, and *Keep it* is new.
  - `a_scan_that_failed_blames_the_camera_only_when_it_was_the_camera`: no scan gives the old
    reason. The same three checks stand with a reason from `scan/checks.rs`; the others are new.
  - `sees_tests`: the old check passed with the wall dark or lit; now it must be lit. The test
    presses the check itself. No product code starts a check or a scan by itself for it.
  - `scan_first_tests`, `tool_tests`, `layout_tests`, `camera_tests` and the rest of `sees_tests`:
    only the set-up (`left` on a display) or the name of the start button changed. `preflight_tests`
    changed in a comment only. No check was loosened.
  - The other tests that ask for a scan of `left` through `run_scan_action` place it already.
- *"Scan" twice.* `camera_tests` and `wall_sim_tests` press "Scan" by its exact label. The practice
  wall is closed in the first and the Studio in the second, so each finds one.
- *Quick Scan.* No use is left in the app, `tryout/`, the skills or the guide's own pages. What
  remains is old changelog entries and generated files: `docs/reference/glossary.md` (1429),
  `site/terms.json`, `site/docs/`.

Fixed:

- `sees.rs`, `no_display`: a computer that lists no displays has none to pick, so *Scan this
  projector* would have been refused with no way out. There it works as before. The words "lumap
  finds only one" are now said only when it does find one.
- `live_camera.rs`: a careful scan that is refused no longer makes the next scan, the lab's too,
  a careful one.
- `docs/ordinary-names.txt`: *Scan the room now* and *Go to the scan* are listed. The names check
  of `cargo xtask check-site-docs` would have failed on them, since the term Quick Scan is gone.

Doubts and debt:

- `cargo xtask docs` has to run and its files be committed before `cargo xtask ci` can pass.
- `panels/scan/preflight.rs:96`: the camera is recognised by the words "The camera". The session
  has no typed reason: `Phase::Failed(String)`, `lumap-session/src/scan/session.rs:102`.
  `camera_hub::Reason` is itself read from words. Every camera reason a scan gives today does say
  "The camera" (`scan/checks.rs`, `session_tick.rs`, `workers.rs`). On the to-do as item 5.
- `lumap-session/src/scan/story.rs`, `drift_for_test` and `reach_for_test`: public, so production
  code could call them; none does. They follow `check_for_test` and `set_done_for_test` beside
  them. The real way in needs a decoded scan and then a drift check, or one projector scanned to
  its end, in real time; the tests here prove what the sheet says, not that a scan gets there. The
  Stop test should drive a real scan when item 1 of the to-do is built.
- Two sentences for one rule: `wall_taken` (`steps/camera_scan.rs:31`) and `scan_refused`
  (`live.rs:265`) say Blackout in different words. `lab/live_safety_tests.rs:125` pins the second.
- `docs/rig/scan.md` says the scan buttons are grey under Blackout. Those on the Camera card, the
  projector, the Studio and a failed scan or drift check are. *Scan again* on a finished scan
  (`panels/scan/done.rs:245`), the status bar, the stage menu and the command palette are not: they
  refuse with the reason once pressed.
- `tape_ui.rs`, `asking`: the question keeps the projector's name, not the show. If another show
  opened under it (from outside, as the dialog holds the window), *Delete for good* would mean the
  projector of that name there. Clear it when a show opens, or check when it is built that it
  cannot happen.
- The program that presses buttons by label (`lab/plugin.rs`, `find`) takes the first "Scan" when
  the practice wall and the Studio are both open.
