# Choose the blur profile between levels, not at the nearest level

Written 2026-12-22. Nothing here was compiled or run by its writer.

## Files changed

- `crates/lumap-vision/src/focus.rs`: `BLUR_SIGMAS` goes from 8 blurs to 57 (`BLUR_LEVELS`): the
  same eight, with seven more spread evenly between each two. `best_sigma_index` takes a slice of levels
  instead of an array of eight; its body is unchanged.
- `crates/lumap-vision/src/graycode_softread.rs`: a level's profile is built when a tile first uses
  it (`OnceCell`), not all of them up front; the contrasts a level is chosen by come from one value
  a stripe width (`expected_p80`) instead of sorting a built table.
- `docs/rig/scan-details.md`: it said "from eight levels".

The room scan (`graycode.rs`) and the close-up scan (`closeup/mod.rs`) both choose through these
functions, so both change with no edit to either.

## Tests written

Both in `graycode_softread.rs`:

- `a_blur_between_the_old_levels_is_read_as_itself`: 1.6 px and 2.5 px of blur are each read to
  within 0.1 px. Fails without the change.
- `a_blur_on_an_old_level_keeps_its_level`: each of the eight old blurs is still chosen exactly,
  and `expected_p80` agrees with the percentile sorted out of the built profile. The first half is
  a guard: it would pass before the change too.

`cargo nextest run -p lumap-vision a_blur_`

The tests this change can break, and must be run with it:

`cargo nextest run -p lumap-vision softread focus closeup reading_error graycode`

Still to be measured by the lane, before and after, from one run of the same test each:

- the share within one sigma in rooms 8 and 10. `every_reading_s_error_is_honest_on_twelve_drawn_rooms`
  prints its room lines only when it fails, so for the numbers make it fail on purpose, locally;
- scan time on the bench room (at most 5 % more).

What the writer's throwaway Python copy of the formulas gave (not the Rust code; one axis, no
floor, no neighbours): the share within one sigma went from 73.1 % to 71.3 % in room 8 and from
72.2 % to 68.9 % in room 10; two rooms
moved away from 68 %: room 11 (68.7 % to 71.0 %) and room 7 (67.5 % to 66.4 %). It chose 1.625 px for 1.6 (was 1.25 or 2) and 2.5 px for 2.5 (was 3).

## To check by hand in the app

Nothing: no control or wording changes.

## To check on the real rig

Scan the same room before and after: the reading should not be slower, and edges on a softly
focused surface should be as good or better.

## Least sure of

- Under noise, a blur that is on an old level no longer snaps to it: in the Python copy a true 3 px
  was read as 3.19 px in rooms 5 and 11, and 2 px as 2.125 in room 9. With equal contrasts the level
  is exactly the old one, which is what the test checks. Readings on such a tile can therefore move
  slightly, against the letter of the to-do.
- Scan time is reasoned, not measured. Before, each camera-pixel width built 8 profiles; now it
  computes 228 single values and builds only the profiles its tiles use, so it does less work with
  fewer than about 8 blurs a width and more with many (a large camera picture of an uneven room).
- `OnceCell` makes `ProfileCache` not `Sync`. Both users keep it in a local variable in a plain loop.
- Above 4.5 px of blur the levels are 0.3 to 0.5 px apart, so 0.1 px is not promised there.

## Left on the to-do

- The two measurements above (coverage in rooms 8 and 10, scan time).
- The camera pixel's width is still rounded to 0.5 px. Part of what that misses is now taken up by
  the blur chosen for it, so it was left.

## Changelog line

Changed: a scan works out how blurred the projector is in finer steps, so on a softly focused surface it places its readings, and says how far off they may be, more truly.
