# draw-thread-stops-copying-scans-and-projects: the camera's expectation feed shares a scan instead of copying it every 50 ms

Not built, not run, not timed. A baseline build was started and stopped before it finished, so
there is no measured "before". By arithmetic only: a scan through a 1920 by 1080 camera holds
2,073,600 pixels at 11 or 12 bytes (white 1, black 1, place 8, confidence 1, band 0 or 1), so
the old code copied 22.8 to 24.9 MB per projector per feed, up to 20 feeds a second (about
0.46 to 0.5 GB a second per projector), on the draw thread, while a camera was watched.

By the code, a feed now copies nothing while the camera's worker holds the scan. The first feed
of each scan, and the first after the worker let it go, still copies all of it once on the draw
thread. The worker still holds a second copy, as it did before: this saves copying, not memory.

**As first written it changed behaviour; the second reading (below) turned that off.** `Expect::set_scan` (lumap-vision `expect.rs`)
tells a new scan from an old one by address. Fresh copies looked like a new scan every feed, so
it rebuilt its table and cleared `coarse_cam` each time, and by reading it could never gather the
2 s it needs to work out the camera's delay. With shared pictures it can. That is what its
comments and tests intend, but in the app `DelaySource::Expect` may now occur, and a fitted
delay replaces the seeded one inside `Expect`, which people, shadow and hand finding read.

## Files changed

- `crates/lumap-session/src/scan/eyes.rs`: `ScanData::share_eye`, `SharedEyes`
- `crates/lumap-session/src/scan/data.rs`, `scan/reorient.rs`: the new field, empty at first
- `crates/lumap-session/src/vision.rs`: `feed_expect_from` uses `share_eye`
- `crates/lumap-session/src/vision_share_tests.rs`: new
- `CHANGELOG.md`, the to-do

## Tests written

    cargo nextest run -p lumap-session --all-features -E 'test(/share_tests|scan::eyes|vision/)'

- `feeding_a_scan_again_copies_none_of_it`: fails with the old feed, whose addresses differ.
- `a_scan_sent_again_is_the_same_scan_to_the_expectation`: fails if `share_eye` copies each time.
- `an_expectation_that_is_only_told_keeps_the_measured_delay`: fails if `only_told` is not heeded.
- `a_shared_eye_is_copied_once_while_somebody_holds_it`: fails if it copies each time, or if the
  scan keeps the copy alive.

The timing, printed and not asserted. For the "before", put the three `Arc::new(eye.….clone())`
lines and `scan.eye(camera)` back in `feed_expect_from` and run it again:

    cargo nextest run -p lumap-session --all-features --run-ignored only -E 'test(/what_one_feed_costs/)' --no-capture

Also run the existing `lumap-vision` `expect` and `lumap-session` presence tests.

## To check by hand in the app

- With a scan and its camera on, compare the frame time in the flight recorder before and after.
- Scan again with the camera on: hands and shadows follow the new scan.

## To check on the real rig

- With a moving look, presence, shadows and hands behave as before for ten minutes.

## Least sure of

- `a_scan_sent_again_is_the_same_scan_to_the_expectation`: the numbers follow the test in
  `expect.rs`, but the fit was not run here.
- `share_eye` assumes nobody changes a scan's pictures after it was shared. The non-test code
  read puts a finished `ScanData` in an `Arc` and makes a new one for each change.
- `feeding_a_scan_again_copies_none_of_it` assumes a put scan is `Ready` at once (true when
  the camera's view in the scan is the one wanted).

## Left on the to-do

- `ShadowInput` in lumap-app `editor/live_camera.rs` (161-162, 243-244) still copies white and
  black; `share_eye` fits there. `camera-expectation-off-frame-loop` touches the same lines.
- `in_camera` on the draw thread, the Project copies, `SyncStamp`, film size, and the smaller ones.

## Second reading 2026-12-22

Read, not built and not run. rustfmt and `todo.py check` pass.

**The delay fit could make things worse, so it is off in the worker** (`Expect::only_told`, set in
`run()` of `vision.rs`). The delay is then what it was before this change: the measured one, or
none. Why:

- A fit replaced a measured delay inside `Expect`, and later measurements were ignored
  (`set_scan` skips them once `has_delay` is true), while `resolve_delay` still dated pictures by
  the measured one.
- A Python copy of `update_delay` with made-up looks and a made-up walker (not lumap, not a real
  camera) stayed right for most looks with nobody there. With somebody walking past a look that
  repeats every 2 to 4 s it moved by a whole round (0.15 s to about 4.2 s, 1.5 s to about 5.5 s),
  from a measured start too.
- With no measured delay it believed the first scores, at 2.0 s of overlap, when only delays near
  0 can be scored: 0.05, 0.4, 0.8, 1.25, then 1.5.
- A larger delay holds `next_detector_secs` still until the pictures catch up, so hand, shadow and
  light timing would stop for as long as the jump, and `taken_secs` goes back, which can lift the pen.
- A still room was safe: no variation, no fit. The delay is not applied twice: `observe` looks
  back by it once, and the detectors only use it to date the picture.

What the fit needs first is the to-do `camera-delay-from-the-show-itself`.

Checked and found sound, by reading:

- Nothing changes a shared picture: the shared ones are copies of their own, and no `make_mut`,
  `get_mut` or interior mutability reaches them. `ScanStore::relocate` changes only the folder.
- A new scan, a shifted one and a turned one are each a new `ScanData` with an empty
  `SharedEyes`, so the address differs; `Expect` holds the old one while it compares, so an
  address cannot be used again.
- The scan holds only `Weak`. The worker lets the old copy go at the next feed that sends another
  scan or leaves the projector out, or when it ends, as before.
- Only the thread that feeds takes the `SharedEyes` lock, no other lock is taken under it, and the
  worker never takes it: no deadlock.

Not covered by a test: that `run()` sets `only_told`. No existing test was changed.

Run first:

    cargo check -p lumap-vision -p lumap-session -p lumap-app --all-features --tests
    cargo nextest run -p lumap-session --all-features -E 'test(/share_tests|scan::eyes|vision/)'
    cargo nextest run -p lumap-vision -E 'test(/expect|motion|shadow/)'

Most likely to fail to compile: `vision_share_tests.rs` (private fields of `Vision` and `Shared`
through `use super::*`), `eyes.rs` `share_eye` (the guard and the `Weak` upgrades), and
`expect.rs` `observe` (`self.only_told` read while `self.projectors` is borrowed).

## Proved 2026-12-22

Run on 2026-12-22 on the merged batch (copilot, overgrowth, draw-thread, docs, clocks):

- `cargo check --workspace --all-features --tests`: `Finished` in 8m 55s, no warning.
- `cargo clippy --workspace --all-features --all-targets -- -D warnings`: `Finished` in 2m 35s, exit 0.
- `cargo nextest run -p lumap-vision -p lumap-session -p lumap-core -p xtask --all-features --no-fail-fast`:
  `3507 tests run: 3490 passed (3 slow), 17 failed, 10 skipped`. 15 of the 17 are in CI's list of failures on the
  base; the other two were this batch's and are fixed (`prints`, `names_tests`).
- After those fixes: `cargo nextest run -p xtask --all-features`: `105 tests run: 105 passed`;
  `cargo xtask check-docs`: `docs agree with the code`; `cargo xtask check-site-docs`: `current (109 files)`.
- The build folder began as hard links to another worktree's, so the logs were checked: every lumap crate was
  compiled from this worktree, and the libraries the tests linked are not shared.

Fixed: nothing; it compiled and passed as written.

Review: `share_eye` holds only `Weak`, the worker keeps the delay it was told, and no existing test was changed. The
sharing tests fail if a feed copies again; the `only_told` test fails if the flag is not heeded.

Not covered by a test: that the worker's `run()` sets `only_told`. The fit needs seconds of a moving look through a
running worker, so a real test of it is not small. Not timed: `what_one_feed_costs...` was not run, so the saving is
still arithmetic. Not tried with a camera.

### On CI, 2026-12-22

Run 51139162472 on `96ba870a` (branch `todos/lead-batch1`): *Format, clippy, docs*, *Website* and *Licences* pass.
Linux tests, all features: `6262 tests run: 6225 passed, 37 failed, 18 skipped`. The 37 names are the 37 that fail on
the base; none is new. Windows and macOS were not run.
