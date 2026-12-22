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

## Second reading

2026-12-22, by a reader who did not write it. Nothing was compiled.

Checked against the source:

- The call: `fit_from_scan_with_photo(&Correspondence, Option<&Gray>)` is public, `scan.white` is
  a `Gray` still owned at that point (it moves into `AuxScanView` later), and it is the size of
  the map. The white is the one put at one exposure with the black, which moves no edge.
- The test's names, imports, types and visibility: `Vec2`, `LensDistortion`'s public fields and
  `identity`, `LensSource` (`Debug`, `PartialEq`), `LensInfo` (`Copy`), `CameraSlot`'s fields. The
  casts are allowed by the workspace lints, `unwrap` by the test module.
- The new test fails without the change: the lens is then dropped as no bend and
  `side.stats.lens.unwrap()` panics. The older test keeps its meaning: its 16 px photo is under
  the 32 px the edge fit needs.
- No held file, no new dependency, and not a "never written-first" kind.

The writer's doubts, worked through with a throwaway Python copy of the lens, blur, Canny, edge
chain, edge fit, sub-pixel reader and flat fit (a copy, so not proof of the Rust):

- All 128 x 128 lit pixels read exactly the projector pixel they would with no bend. Every pattern
  is as bright as its inverse here, so the exposure gains start, and stay, at 1.
- The flat fit gets 36 grid points (6 by 6), over the 24 it needs. Its misfit with no bend is 0
  px, so no bend can gain the 0.12 px it asks for: the light alone gives `Identity`, k1 = 0. That
  held for all eight blur levels the reader may pick, not only the sharpest.
- The edge fit keeps four chains (the board's sides, 286 to 532 points); the lit square's sides are
  125 px, under the 150 it needs. It gives k1 = 0.0300 with error 0.0003, so `from` is `Edges`, and
  the 0.005 the test allows has room.

Status `open` is right: `todo.py claim` refuses a `later` task and `todo/README.md` (rule 7) says to
set it back when it is wanted. The to-do's own text still says it is parked; that goes when the lane
deletes the file. If this change is sent back or dropped, set it to `later` again.

For the lane:

- The exposure solver was reasoned through, not copied. If the `Edges` assert fails, print
  `scan.exposure.gains` first: they should all be 1.
- Run `cargo xtask docs` for `docs/rig/scan-details.md`, and add the changelog line above.
- Not confirmed: the time the edge fit adds per extra camera on a 1080p photo, and a real rig.

Verdict: ready for the lane

## Proved by the lane

On the fourth crew's integration branch, merged on top of the pull request's tip 8eff8319, built on Linux.

- Stands at: tests pass.
- `cargo nextest run -p lumap-core -p lumap-vision --all-features --no-fail-fast`: 1546 tests run: 1545 passed, 1 failed, 2 skipped; the one failure, `every_reading_s_error_is_honest_on_twelve_drawn_rooms`, also fails on the pull request's tip. `cargo nextest run -p lumap-session -p lumap-app --all-features --no-fail-fast`: 3190 tests run: 3156 passed (1 slow), 34 failed, 8 skipped; the same 34 fail on the untouched tip 8eff8319 (34 run: 0 passed, 34 failed), none is this change's. `cargo clippy --workspace --all-targets --all-features -- -D warnings`: finished, no warning.
- Formatting, file lengths and the website's docs check pass on the same tree.
- Not done here: the Windows and macOS builds, and everything under "To check by hand" and "To check on the real rig".
