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
