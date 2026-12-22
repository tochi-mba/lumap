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
  were almost one, and `Room3d::says` says how well it is known.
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
  room map says "Drawn flat: ... almost the same spot ..." and then "The two scans did measure how
  wide this camera sees, to about N %." It wraps and is not cut off.
- With two spots far apart, the line is as before.

## To check on the real rig

- Something standing off the wall in view. Map a spot, turn the phone about 5 degrees and move it
  a few centimetres up or down, map another. A percentage should show. Real readings are noisier
  than drawn ones: if it never shows, the limits `MISFIT` and `CHANGED` in `focal.rs` are too tight.
- The same with the projector nudged, and with the phone's zoom changed: no percentage.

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

When two walkaround spots were scanned from almost the same place, lumap measures how wide the camera sees from how far it turned, and says how well it knows it.
