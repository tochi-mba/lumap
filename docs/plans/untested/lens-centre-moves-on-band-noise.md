# lens-centre-moves-on-band-noise

Written, not built or run in Rust.

## Files changed

- `crates/lumap-vision/src/lens.rs`: new private `count_apart`; the F-test for a moved centre in
  `refine_lens_f_tests` uses its count instead of every reading. The tests for `k1` and `k2` are
  unchanged.
- `crates/lumap-vision/src/lens/tests.rs`: two tests, and one doc comment put right.
- `todo/lens-centre-moves-on-band-noise.md`: a dated note.

What it does: the misses are added up along each camera row and each camera column. Their squares,
over the sum of every miss squared, say how many readings err together (about 5 to 8 here), and the
number of readings is divided by that.

## Tests written

`cargo nextest run -p lumap-vision lens::` runs all of the lens tests. The new ones:

- `cargo nextest run -p lumap-vision readings_that_err_together_do_not_move_the_centre_in_rows_or_columns`:
  the to-do's room (one misread in 10), then a room turned on its side (one in 9). Red without
  the change: put `n_in` back in place of `count_apart(s, moved, mask, ref_f)?`. For the second
  half alone, leave out `.max(shared(&columns))`.
- `cargo nextest run -p lumap-vision a_centre_that_is_really_off_is_still_found_in_8_px_bands`:
  green before the change too. It guards against counting too few readings. Red if the condition
  is replaced with `false`.

Must still pass: `multi_plane_room_and_plumb_edges_recover_k1_0_03_and_relief`, and the three
`eight_px_bands_*` tests.

## What a Python copy of the fit says

A throwaway copy of `fit_joint_room` and `refine_lens_f_tests`, NOT lumap (4.61 is needed to pass):

| Room | F before | F after | Centre after |
|---|---|---|---|
| `k1` 0.03, one misread in 10 | 4.92, moved to (148, 85.2) | 0.88 | stays |
| the same on its side, one in 9 | 8.0, moved 19 px | 1.3 | stays |
| `k1` -0.1, centre really at (176, 82) | 206.7 | 80.7 | (164.8, 82.8) |

The fault is commoner than the to-do thought. With 8 px stripes falling at random places on the
room, the centre moved wrongly in 42 of 96 rooms with `k1` 0.01 or 0.03, and in none after. It never
moved wrongly at -0.03 or -0.1. A centre really 18 to 22 px off was still moved in 42 of 48 rooms
with `k1` 0.1 or -0.1 (48 before), 21 of 24 at -0.05 (24 before) and 9 of 24 at 0.03 (16 before,
when stripes alone moved it about as often).

Using the smaller count for `k1` as well was tried and left out: of 24 rooms with a real bend of
0.01 it kept 6, not 24, and no false `k1` or `k2` was seen without it.

## To check by hand in the app

Nothing on screen changes.

## To check on the real rig

Nothing new. A scan that read 8 px stripes and gave a small bend may now keep the lens's centre in
the middle of the picture.

## Least sure of

- Everything in Rust: nothing was compiled. The to-do's own room passes the old test only narrowly
  (4.92 against 4.61); the room on its side is the firmer red run.
- The copy leaves out the two 10 % flat-wall gates. A search for the best single plane over a range
  of bends (`k1` only) still missed 11.5 %, 12.1 % and 13.0 % of the three test rooms' cells, so all
  should be fitted as rooms. The tests assert `fit.rule.is_some()`, so they fail loudly if not.
- Stripes that run slantwise in the picture are summed only along rows and columns. In the copy, a
  projector rolled by 1 to 20 degrees moved no centre wrongly at 8 px, before or after.
- `lens.rs` is close to its 1000 lines.

## Left on the to-do

- The red runs above.
- Seen in the copy, not fixed and not confirmed in Rust: readings 16 px wide (`band` 4, still taken
  as fine) moved the centre wrongly by a wide margin (F up to about 900), before and after this
  change. A likely cause is `Correspondence::clean`, which drops any projector pixel shared by over
  30 camera pixels, so that mostly part-seen stripes are left. That needs its own look, and
  `correspondence.rs` is held by another crew.

## Changelog line

A scan that could only read coarse stripes no longer mistakes them for a lens whose bend is off the middle of the picture.

## Second reading

By an agent that did not write it. Nothing was compiled, and no code was changed.

- **The statistics.** Shared errors make both the gain and its chance size grow by about the number that err together, so
  dividing the count by it is the right correction. The count goes in as `n`: the second degrees of freedom are `n - 11`.
  `f_test_1pct` refuses `n <= 15` before it subtracts, so a count of 0 or below the number of parameters means "do not move",
  never an underflow, a division by zero or a NaN. `together` is held at 1 or more, so the count never exceeds the readings;
  misses that are all 0 give the full count and the test then refuses `rss_ext <= 1e-12`. `fit_joint_room` wants
  24 readings first; with so few, a smaller count only makes the centre stay.
- **`count_apart(..)?`** cannot newly lose a fit: the same fit at the same centre already succeeded in `rss`.
- **Rows and columns.** The larger of the two is taken, so a camera on its side is covered (the second half of the first
  test). Readings are thinned in picture order, which leaves many in every row and column. A slant between the two is covered
  only in part, as said above.
- **The first test is red on the old code** by the copy's numbers, which came out the same when run again: F 4.92 in rows
  (narrow) and 8.0 in columns, against 4.61. After: 0.88 and 1.32.
- **The second test is a real guard, but a coarse one.** A centre that stays is 17.9 px off and the limit is 14.3; the copy
  finds one 11.2 px off, with `k1` -0.1065 (limit 0.02 from -0.1). It goes red if the centre
  is never moved. F is 80.7 where 4.61 is needed, so a count up to about 17 times too small would still pass.
- **The cost is as stated**: with a slight bend (0.03) a centre really off is found in 9 of 24 rooms, not 16. At that bend the
  old test moved it about as often by stripes alone, so little that could be trusted is lost.
- `lens.rs` is 987 lines. No signature changed; `exposure::solve`, `Solver`, `GrayCode::axes` and `Decoder::finish` are not touched.

Existing tests whose result could change, because they fit a lens to a room and could keep a bend: in `lens::tests`,
`multi_plane_room_and_plumb_edges_recover_k1_0_03_and_relief`, `eight_px_bands_do_not_move_the_centre_of_a_real_bend`,
`eight_px_bands_and_five_percent_misreads_give_the_rule_within_0_3_px_and_flag_95_percent` and
`eight_px_bands_alone_add_no_second_bend_term_to_a_straight_lens`. Outside it, whatever scans a room with depth: run all of
`lumap-vision`, and `cargo nextest run -p lumap-session scan::`.

Verdict: ready for the lane, with doubts (the first half of the first test is red on the old code by a narrow margin in a Python copy; the lane should do that red run)
