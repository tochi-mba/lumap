# draw-thread-stops-copying-scans-and-projects: the camera's expectation feed shares a scan instead of copying it every 50 ms

Not built, not run, not timed. A baseline build was started and stopped before it finished, so
there is no measured "before". By arithmetic only: a scan through a 1920 by 1080 camera holds
2,073,600 pixels at 11 or 12 bytes (white 1, black 1, place 8, confidence 1, band 0 or 1), so
the old code copied 22.8 to 24.9 MB per projector per feed, up to 20 feeds a second (about
0.46 to 0.5 GB a second per projector), on the draw thread, while a camera was watched.

By the code, a feed now copies nothing while the camera's worker holds the scan. The first feed
of each scan, and the first after the worker let it go, still copies all of it once on the draw
thread. The worker still holds a second copy, as it did before: this saves copying, not memory.

**It changes behaviour, and needs a reviewer.** `Expect::set_scan` (lumap-vision `expect.rs`)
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
- `the_cameras_delay_is_found_from_what_the_feed_sends`: fails if `share_eye` copies each time.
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

- With a moving look, presence, shadows and hands behave at least as well as before for ten
  minutes: the live delay fit may now run for the first time.
- A camera with no measured delay: is the delay it now finds right?

## Least sure of

- The live delay fit on real pictures: a wrong fit would now matter where it could not before.
- `the_cameras_delay_is_found_from_what_the_feed_sends`: the numbers follow the test in
  `expect.rs`, but the fit was not run here.
- `share_eye` assumes nobody changes a scan's pictures after it was shared. The non-test code
  read puts a finished `ScanData` in an `Arc` and makes a new one for each change.
- `feeding_a_scan_again_copies_none_of_it` assumes a put scan is `Ready` at once (true when
  the camera's view in the scan is the one wanted).

## Left on the to-do

- `ShadowInput` in lumap-app `editor/live_camera.rs` (161-162, 243-244) still copies white and
  black; `share_eye` fits there. `camera-expectation-off-frame-loop` touches the same lines.
- `in_camera` on the draw thread, the Project copies, `SyncStamp`, film size, and the smaller ones.
