# the-phones-focal-length

Written 2026-12-22, not built and not run. The maths was tried first in a small numpy simulation
outside the repository (same scene, same steps); that is where the limits in `focal.rs` come from.
It is not proof of the Rust.

## Files changed

- `crates/lumap-vision/src/calib/focal.rs` (new): the focal length from a turn of the camera.
- `crates/lumap-vision/src/calib/mod.rs`: declares it.
- `crates/lumap-vision/src/stereo_fit.rs`: `refine` takes the errors as a function, so both fits
  use it; `across` is a function of its own; `mul`, `off_line`, `cost`, `Step::essential` and
  `Refine::errors` are `pub(crate)`. Nothing here should change what the two-camera fit gives.
- `crates/lumap-vision/src/stereo_pose.rs`: `same_camera`; `matched`, taken out of `room`;
  `NotKnown::SameSpot` carries an `Option<Focal>`, so `NotKnown` is no longer `Eq`.
- `crates/lumap-session/src/scan/room3d.rs`: `from_maps` asks for the focal length when both spots
  were almost one, and `Room3d::says` says that it was measured, on what condition, and no per cent.
- `docs/rig/scan-details.md`, `docs/rig/several-cameras.md`, `docs/plans/one-scan.md`. The site's
  pages are not made again: `cargo xtask docs`.
- `todo/the-phones-focal-length.md`: rewritten to what is left.

## Tests written

`cargo nextest run -p lumap-vision stereo_pose`:

- `a_nudged_phone_gives_its_focal_length_within_two_percent`
- `a_projector_moved_between_the_scans_gives_no_focal_length`
- `another_zoom_or_picture_size_is_another_camera`
- `a_flat_wall_gives_no_focal_length`
- the tests that were there prove that the two-camera fit still gives what it did (three of them
  only changed `SameSpot` to `SameSpot(_)` or `SameSpot(None)`)

`cargo nextest run -p lumap-session room3d`:

- `a_nudged_camera_says_what_its_lens_is_and_another_size_is_another_camera`

Also `cargo check -p lumap-app --tests`: it uses `Room3d`.

## To check by hand in the app

- Rig, Camera, *Use walkaround*, with two spots mapped from almost one place: the line under the
  room map says "Drawn flat: ... almost the same spot ..." and then "The two scans also show how wide
  this camera sees, if it made both and the projector and the zoom did not change." It wraps and is
  not cut off.
- With two spots far apart, the line is as before.

## To check on the real rig

- Something standing off the wall in view. Map a spot, turn the phone about 5 degrees and move it
  a few centimetres up or down, map another. The sentence about how wide the camera sees should show. Real readings are noisier
  than drawn ones: if it never shows, the limits `MISFIT` and `CHANGED` in `focal.rs` are too tight.
- The same with the projector nudged, and with the phone's zoom changed: no such sentence. A small nudge may slip through.

## Least sure of

- Whether real scans pass `MISFIT`: noise is measured from how evenly neighbouring readings are
  spaced, and errors that run smoothly across the picture do not show in that. Failing says nothing
  about the lens, never something wrong.
- In the simulation about one pair in ten with a projector moved 10 px still gave an answer at 0.05
  to 0.2 px of noise, at worst 5 % off (with `UNSURE` at 0.03; the code's 0.015 was not tried). In the tests' drawn scans (0.02 px) all were refused.
- The simulation did not run `lens::fit_from_scan`, which hands `from_maps` the lens's bend. It
  held with bends 0.02 off; a worse one may make the session test fail.
- The time ten starts take (guessed at a second or two in a release build).
- Whether the walkaround lets a second photo from almost one place through: it refuses one from the
  very same place.
- Walkaround spots do not say which camera made them; `from_maps` takes them for one, as its
  module's text did before. A different camera with a picture of the same size is only caught as a
  changed zoom.

## Left on the to-do

Keeping the number (`scan.toml`, a saved file: never written first), measuring it when a room is
scanned again, using it for shapes, joining it with the guess and the right angles, the finish
sheet's sentences, the ADR. Lines needed in files others hold:

- `crates/lumap-session/src/scan/data.rs`, `ScanInfo`:
  `#[serde(default, skip_serializing_if = "Option::is_none")] pub focal: Option<FocalInfo>`, and
  `focal: None` where `build` makes it (grep for every other `ScanInfo {`).
- `crates/lumap-app/src/editor/panels/scan/done.rs`: the sentences in the to-do.

## Changelog line

When two walkaround spots were scanned from almost the same place, lumap can tell how wide the camera sees from how the picture changed, and says so under the room map.

## Second reading

Read, not built. The numbers come from a port of `from_a_turn`, `refine` and `judge` to a throwaway
simulation outside the repository (200 random pairs of each kind, 640 and 1280 wide pictures, 0.03 to
0.2 px of noise put straight on the grid): not the Rust, and not a real scan.

**Checked.**

- `NotKnown` without `Eq`: nothing that holds it derives `Eq` or `Hash` or is a map's key
  (`Room3d`, `RoomJob`). `SameSpot` is only matched in stereo_pose.rs, its tests and room3d.rs. The
  `SameSpot` in `walkaround_ui.rs` and `walkaround/check.rs` is `SpotChange`'s, and the `NotKnown` in
  `windows_back_ui.rs` and `screens_back.rs` is `Way`'s: no file another crew holds breaks.
- `refine`: its two callers in `pose` pass the same function as before, and the steps, their order,
  the start, the 40 rounds and the stop are untouched; `across` does the same sums in the same order.
  The two-camera fit should give the same numbers to the last digit.
- Names, types, visibility and imports in every changed line; formatting; every file under 1000
  lines. None of doubt.rs, merge.rs, depth.rs, correspondence.rs, reading_error.rs,
  graycode_error.rs, homography.rs or lens.rs is touched.
- The tests' own scenes in the writer's simulation: all come out as asserted, except what
  `lens::fit_from_scan` finds in the session test's scans, which nothing here ran.

**Fixed.** The sentence on screen claimed more than is known, so it gives no per cent now and says
what it takes for granted. Where the limits as written gave an answer:

| Between the scans | Answers of 200 | Further off than the stated per cent | Worst |
|---|---|---|---|
| nothing changed | 102 | 2 | 2.8 % |
| projector moved 10 px | 14 | 5 | 8.7 % |
| projector moved 5 px | 21 | 6 | 5.9 % |
| projector moved 3 px | 36 | 5 | 18.9 % |
| zoom changed 5 % | 1 | 1 | 7.1 % |
| zoom changed 2 % | 7 | 3 | 9.1 % |
| another camera, another bend | 0 | 0 | |
| box 8 cm off the wall | 14 | 2 | 4.9 % |
| box 3 cm off the wall | 0 (all flat) | 0 | |

So 1 to 3 % of all changed pairs, but about a quarter of the answers such pairs give. The docs, the
note in `focal.rs` and the to-do say so, and the to-do has a new first step: refuse better before the
number is kept or used. `lens-from-two-scans-on-one-spot` has a note not to start it.

**Not confirmed.**

- Two cameras can reach `from_maps`: the walkaround uses the camera chosen at the time and a spot does
  not record which. The sentence now says "if it made both". Two cameras that scanned together go
  through `work_out_room`, which never asks for a focal length.
- In the simulation about one good pair in five was refused as changed; real readings may do worse.

**For the lane to watch.** The session test's `SameSpot(Some(_))` first (it hangs on the lens
`fit_from_scan` finds); then the older `stereo_pose` tests, which must not change; then the time of the
new tests (ten starts each in a test build). `Focal::percent` is only used by a test until the to-do's
later steps.

Verdict: ready for the lane, with doubts (the stated error does not hold when the projector or the zoom changed a little; nothing may keep or use the number until that is mended)
