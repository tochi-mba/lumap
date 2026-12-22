# extra-cameras-check-lens-on-edges

Written 2026-12-22, not built or run.

## Files changed

- `crates/lumap-session/src/scan/multicam.rs`: `MultiCamCapture::finish` gives the extra camera's
  own photo of the white to `fit_from_scan_with_photo` (it called `fit_from_scan`, without one).
  In its tests: one new test, and the camera slot literal of
  `two_camera_single_projection_decodes_saves_and_reloads_aux_views` moved to a helper,
  `side_slot`, that both tests use. No other function is touched.
- `docs/rig/scan-details.md`: one sentence under "Relief and the lens bend".
  `cargo xtask docs` has to be run for its page in `site/`.

## Tests written

- `an_extra_cameras_lens_is_found_from_the_straight_edges_in_its_white_photo`:
  `cargo nextest run -p lumap-session an_extra_cameras_lens_is_found`
- The test beside it was edited (the helper), so run both:
  `cargo nextest run -p lumap-session multicam`

## To check by hand in the app

Nothing on screen changes.

## To check on the real rig

Scan with a second camera that sees a door or a window frame. `views/<camera>/scan.toml` in the
scan's folder: `[stats.lens]` has a `k1`, and `from` may now be `edges` or `combined`. Straight
edges in that camera's photo should be the straighter for it.

## Least sure of

- The new test's numbers were reasoned from the code, not run. It counts on the stripes alone
  giving no bend (the lit square is 128 px of a 640 px picture, where k1 = 0.03 moves nothing by
  half a pixel), on at least 24 of the flat fit's 22 px grid points falling in that square (36 by
  count), and on the exposure solver leaving the white photo's edges as they are.
- If the light-only fit does find some small bend, `from` would be `Combined` or `Edges`
  depending on the errors, and the `Edges` assert is the one that would fail.
- The edge fit replaces k1 only and keeps the light's k2, as it does for the main camera.

## Left on the to-do

Nothing in the code. Not changed, and not asked for: `room3d::from_maps` works from two maps with no photos, so
it still fits without them.

## Changelog line

An extra camera's lens bend is now checked against the straight edges in its own photo, as the main camera's is.
