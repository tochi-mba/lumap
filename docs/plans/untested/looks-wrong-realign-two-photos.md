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
