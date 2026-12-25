# settings-and-guide-agree-on-camera-time: one time for setting the camera

Written 2026-12-22 by reading. Not compiled, not run.

No scan with a measured time was found in the repository. Both places say "up to about a minute
with each projector", made from the scan's own waits: 8 s for the camera to say what it has, 30 s
to set it and 8 s for a focus walk begun before those end, 46 s in all, said by `how_long::words`.

## Files changed

- `crates/lumap-session/src/scan/camera_set.rs`: `longest_to_set_camera`, the sum of the three
  waits. No wait is changed.
- `crates/lumap-session/src/scan/session.rs`: gives it out.
- `crates/lumap-app/src/editor/panels/settings.rs`: the hover of *Let lumap set the camera for a
  scan*, and one `use` line.
- `crates/lumap-app/src/editor/ui_tests/sees_tests.rs`: the test.
- `crates/lumap-session/src/scan/camera_set_tests.rs`: the test that holds the guide's row.
- `docs/rig/scan.md`: one row of the table of times. The lane runs `cargo xtask docs`.
- `CHANGELOG.md`, the to-do's note.

## Tests written

- `the_guide_says_the_longest_that_setting_the_camera_takes`: the words for the longest time, and
  that the guide's row has them. It fails on the old row.
  `cargo nextest run -p lumap-session --all-features -E 'test(the_guide_says_the_longest_that_setting_the_camera_takes)'`
- `the_switch_that_sets_the_camera_says_how_long_that_takes`: opens Settings, rests the pointer on
  the checkbox and reads the time in the hover. It fails on the old words.
  `cargo nextest run -p lumap-app --all-features -E 'test(the_switch_that_sets_the_camera_says_how_long_that_takes)'`

Then `cargo clippy -p lumap-session -p lumap-app --all-features --all-targets -- -D warnings` and
`cargo xtask check-docs`.

## To check by hand in the app

- Settings, Scanning: the hover of *Let lumap set the camera for a scan* reads well.

## To check on the real rig

- Time from "Setting the camera" on the scan sheet to the first white of the scan, with a Windows
  webcam and each projector. Compare it with "up to about a minute".

## Least sure of

- The to-do says the 30 s limit makes "up to half a minute" true. It does not: see the sum above.
  When every answer and picture is slow too, the last ones can pass a minute by a few seconds, and
  a camera that is moved is set a second time. Hence "about". What is usual is not measured.
- That the tooltip is up six steps after the pointer rests on the checkbox in the Settings window,
  as it is for the tiles in `content_tests.rs`.

## Left on the to-do

A measured time from the rig, if it differs. Otherwise nothing once the test passes.

## Second reading

Read 2026-12-22 against the source by an agent that did not write it. Nothing was compiled or run.

Checked:

- `editor::scan` re-exports `lumap_session::scan::*`, so `scan::how_long` and `scan::session` both
  resolve in the app. A `pub use` from `session.rs` is used the same way for `REREAD_IN_SHOW` and
  `viewpoints_left`.
- `how_long::words` rounds up to the next half minute: "about half a minute" for 30 s, "about a
  minute" for 46 s. The hover reads "... and holds them, which takes up to about a minute with each
  projector. ..."
- `docs/rig/scan.md`: only the one row differs from the base.
- The hover test does as `content_tests.rs`, `camera_tests.rs`, `disabled_reason_tests.rs` and
  `update_tests.rs` do: a step is 0.25 s in egui_kittest 0.37, a tooltip waits 0.5 s, six steps are
  1.5 s.

Fixed:

- `camera_set.rs`: `LIMIT` is private again. `longest_to_set_camera` adds `LIST_WAIT`, `LIMIT` and
  `FOCUS_LIMIT`, because 30 s alone was not the longest. `session.rs` and `settings.rs` use it.
- `docs/rig/scan.md` and `CHANGELOG.md`: "about a minute" for "about half a minute".
- `camera_set_tests.rs`: a new test holds the guide's row to the code.
- `sees_tests.rs`: the time is written out, where the test made it with the code it checks.

Per test, without the change:

- `the_switch_that_sets_the_camera_says_how_long_that_takes` fails: the old hover says "about 15
  seconds".
- `the_guide_says_the_longest_that_setting_the_camera_takes` fails: the old row says "About 20
  seconds for each projector". It also fails when a wait changes enough to change the words.

Not decided by reading: how long setting a real camera usually takes.

Verdict: ready for the lane.
