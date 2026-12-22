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
