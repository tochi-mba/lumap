# The same time for setting the camera (settings-and-guide-agree-on-camera-time)

Written 2026-12-22 by reading. Not built, not run, no test run. Words only; no behaviour changed.
Site docs not regenerated: run `cargo xtask docs`.

Both places now say that setting the camera "can take half a minute or a little more with each
projector". No measurement was at hand. "Up to half a minute", which the to-do offered, is not
quite true of `scan/camera_set.rs`: the 30 s of `LIMIT` start only once the camera has said what it
has (up to 8 s, `LIST_WAIT`), and a focus walk already under way at 30 s is let finish (8 s of its
own, `FOCUS_LIMIT`, and the last photos). The search runs anew for each projector.

## Files changed

- `crates/lumap-app/src/editor/panels/settings.rs`: the hover of *Let lumap set the camera for a scan*.
- `docs/rig/scan.md`: the paragraph "lumap sets the camera", with what happens when time runs out.
- `crates/lumap-app/src/editor/ui_tests/sees_tests.rs`: one test. `CHANGELOG.md`: one line.

## Tests written

- `settings_and_the_guide_say_the_same_time_for_setting_the_camera`:
  `cargo nextest run -p lumap-app --all-features -E 'test(/settings_and_the_guide_say_the_same_time/)'`.
  It hovers the real checkbox and reads the guide; it fails with either old text.

## To check by hand in the app

- Settings: the hover of *Let lumap set the camera for a scan* reads well and stays in the window.

## To check on the real rig

- Time the *Setting the camera* headline for each projector in a normal scan. If it is always much
  shorter, say the measured time in both places and in the test.

## Least sure of

- That 26 frames after scrolling and 6 after hovering are enough for the hover to show (copied
  from `surface_inspector_tests.rs`).

## Left on the to-do

A measured time from the rig, and proving this change.
