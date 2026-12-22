# What the wall gives back: the arithmetic

Written, not built or run. It is the pure part: no scan takes the photos yet and nothing calls it.

## Files changed

- `crates/lumap-vision/src/room_fields/gives_back.rs` (new): `ColourPhotos`, `GivesBack::measure`,
  `GivesBack::get`, `GivesBack::adds_up`.
- `crates/lumap-vision/src/room_fields/gives_back_tests.rs` (new).
- `crates/lumap-vision/src/room_fields/mod.rs`: declares the module and re-exports the two types.
- `crates/lumap-vision/src/exposure.rs`: `quantile` is `pub(crate)`, so it is not written twice.
- `todo/what-the-wall-gives-back.md`: rewritten to what is left.

## Tests written

All in `room_fields::gives_back::tests`, run by
`cargo nextest run -p lumap-vision gives_back`:

- `coloured_walls_give_back_their_own_mix`: every one of the nine numbers within 5 % on cream,
  green, red and white.
- `what_is_too_dark_burnt_out_or_shiny_is_unknown`
- `photos_at_other_exposures_are_scaled_by_the_unlit_wall`
- `a_spot_somebody_passed_in_front_of_is_unknown`
- `a_projector_that_adds_light_to_its_white_still_tells_its_colours`
- `photos_that_do_not_belong_together_or_show_nothing_measure_nothing`

The drawn room and the same arithmetic were copied into a throwaway Python script to choose the
numbers: worst error 1.5 % without noise, 4 % with one level of noise either way, and the unknown
spots came out unknown. That script read the map straight from the room's geometry, not through
`Correspondence::invert`. It is not a run of this code.

## To check by hand in the app

Nothing: the app does not reach it yet.

## To check on the real rig

Once a scan takes the six photos: a coloured wall, a white door and something lacquered. The door
must be measured, the lacquer's shine must not.

## Least sure of

- The camera's curve is taken to be sRGB. A camera with another curve gives other numbers.
  `adds_up` far from 1 is a sign of that, or of a projector that adds light to its white.
- A shine is told only by being over 1.5 times as bright as the whitest 2 % of the picture. From one
  camera a weaker shine cannot be told from pale paint, so it is measured as paint, and so is the
  soft skirt round a shine. A small white thing (under 2 % of the picture) in a room with nothing
  else pale comes out unknown.
- Something much closer to the projector than the wall is brighter for that alone; past 1.5 times
  it comes out unknown.
- The limits (25 camera steps, a tenth out of step) come from the drawn room, not from a rig.
- Whether every pixel the tests read is a reading, not a filled one, in the map
  `Correspondence::invert` makes at 160 x 90 from 320 x 180.
- Clippy pedantic on the new files was judged by eye.

## Left on the to-do

- Taking the photos (`scan/session.rs`, `scan/session_tick.rs`, through `scan-shot-list`), the time
  said in `how_long.rs`, and the picture of unlit places for a camera that changes its exposure.
- Never written first, so left out: saving the result with the scan. The line needed in
  `crates/lumap-session/src/scan/data.rs` (held by the second crew), in `ScanData`:
  `pub gives_back: Option<lumap_vision::room_fields::GivesBack>,`, set to `None` in every literal,
  with its saving and loading.
- The words on screen and the sentence in `docs/rig/scan-details.md`, when a scan does it.

## Changelog line

None yet: nothing a person can reach. If the lane wants one: "Groundwork: lumap can work out how
much red, green and blue every spot of the room gives back from six photos; no scan takes them yet."

## Second reading

Read against the source, not built or run.

Checked:
- As a compiler: every name, signature, field, import, visibility and cast in the four Rust files,
  the module and its test path, the re-exports, and the clippy pedantic rules by eye. No error found.
- `Correspondence::invert` at 160 x 90 from 320 x 180, worked through in a throwaway script (not a
  run of this code): every projector pixel has 1 to 4 camera readings of its own, so nothing the
  tests read is a filled value. `measure` asks `ProjectorMap::reading`, which leaves filled ones out.
- The numbers of all six tests, in the same script with the map that `invert` makes: all would
  hold. Worst error 0.9 % at one exposure and 1.5 % at six; the first lacquered spot is 1.9 times as
  bright as the whitest thing (the limit is 1.5) and at most 226 of 255; 156 pixels lie behind the
  sleeve (the test asks for 50) and all come out unknown; `adds_up` is 1.002 and 0.752.
- Nothing in the workspace measures colour this way already. `albedo_luma` is brightness from one
  photo, and `exposure::solve` works in the photo's numbers, as the to-do says.
- The to-do says plainly that nothing calls this yet and what is left. The saving is left out, as it
  must be. No held file and no `CHANGELOG.md` was touched.

Fixed: the camera's curve was written out again; it is now
`lumap_core::borrow_colour::colour::to_linear`, which has the same formula and is already used from
other crates.

Doubts, for whoever goes on:
- The half grey photo only serves to throw out spots that are out of step, and no test covers that:
  all six would still pass with the grey rule taken out. A sleeve in the grey photo alone would test it.
- No test has a filled pixel in its map, so none would notice `reading` turned into `get`.
- `GivesBack` derives `PartialEq` over `NaN`, so one with any unknown spot is not equal to itself.
  A save-and-load test must compare through `get`.
- While it measures, `measure` also holds 56 bytes a spot: about 116 MB more at 1920 x 1080.
- The sRGB curve and shine told by brightness alone stay open until the real rig, as said above.

The lane should watch: the closures given to `reach` as `fn(&Spot) -> f32`, and clippy on both new
files.

Verdict: ready for the lane, with doubts (the half grey rule and filled pixels have no test; the
camera's curve is assumed)

## Proved by the lane

On the fourth crew's integration branch, merged on top of the pull request's tip 8eff8319, built on Linux.

- Stands at: tests pass.
- `cargo nextest run -p lumap-core -p lumap-vision --all-features --no-fail-fast`: 1546 tests run: 1545 passed, 1 failed, 2 skipped; the one failure, `every_reading_s_error_is_honest_on_twelve_drawn_rooms`, also fails on the pull request's tip. `cargo nextest run -p lumap-session -p lumap-app --all-features --no-fail-fast`: 3190 tests run: 3156 passed (1 slow), 34 failed, 8 skipped; the same 34 fail on the untouched tip 8eff8319 (34 run: 0 passed, 34 failed), none is this change's. `cargo clippy --workspace --all-targets --all-features -- -D warnings`: finished, no warning.
- Formatting, file lengths and the website's docs check pass on the same tree.
- Not done here: the Windows and macOS builds, and everything under "To check by hand" and "To check on the real rig".
