# band-noise-k2-guard-test

Written, not built or run. Tests only: no production code changed.

## Files changed

- `crates/lumap-vision/src/lens/tests.rs`: two tests.
- `todo/lens-centre-moves-on-band-noise.md`: a new to-do for what was found on the way.
- `todo/band-noise-k2-guard-test.md`: a dated note.

## Tests written

Both go through `fit_from_scan`, the function a scan calls. Run them with
`cargo nextest run -p lumap-vision eight_px_bands`
(this also runs the older `eight_px_bands_and_five_percent_misreads_...`).

Each pins a guard in `refine_lens_f_tests` (`crates/lumap-vision/src/lens.rs`):

- `eight_px_bands_alone_add_no_second_bend_term_to_a_straight_lens`: no bend, 8 px bands, the
  whole picture and then only its middle 240 x 120. Pins the filter on `k2`,
  `.filter(|&r| f_test_1pct(cur, r, n_in, 8, 1))`. To see it go red, replace that filter's
  condition with `true`: the "middle" room should then keep `k2` = -0.0075. The "whole" room
  stays green under that edit, because its search finds no `k2` worth having at all; it goes red
  if the first `f_test_1pct` (on `k1`) is replaced with `true`.
- `eight_px_bands_do_not_move_the_centre_of_a_real_bend`: `k1` 0.03, 8 px bands, one misread in
  20. Pins `if f_test_1pct(cur, br, n_in, 9, 2)`. To see it go red, replace that condition with
  `true`: the centre should go from (160, 90) to about (143, 88).

Those numbers come from a throwaway Python copy of `fit_joint_room` and `refine_lens_f_tests`,
not from lumap. In it F for the middle room's `k2` is 2.3 (6.6 needed) and for the centre 2.2
(4.6 needed), so neither verdict is close.

The lane must make each edit once, see the red, and undo it: the to-do asks for that to be said in the commit, and
it has not been done.

## To check by hand in the app

Nothing: no behaviour changed.

## To check on the real rig

Nothing.

## Least sure of

- The Python copy leaves out the flat-wall fit and `evaluate_rule_gate`, and uses another
  eigenvector routine. That the "middle" room is fitted as a room with depth, not a flat wall, is
  reasoned, not computed; the test asserts `fit.rule.is_some()`, so it fails loudly if not.
- If a test fails as written, suspect the fit, not the test.

## Left on the to-do

- Seeing each test go red with its guard opened (above), then closing it.
- The to-do asks that the centre stay put in a room with no bend. That is true but proves
  nothing: with no bend kept, the centre search is skipped. Hence the second test, with a bend.
- The same Python copy says the centre guard can be fooled in the same bent room with one misread
  in 10 (F 4.9, 4.6 needed). Not confirmed in Rust, not fixed here: to-do
  `lens-centre-moves-on-band-noise`.

## Changelog line

None needed (the to-do says so: the fit is unchanged). If the lane wants one: Two new tests hold
the lens fit to adding no second bend term and no moved centre because of 8 px stripe noise.

## Second reading

Read, not built or run in Rust.

- As a compiler: every helper, field and type the two tests use exists and is visible from
  `lens/tests.rs` (`with_k1` is private to the parent module, which a child may call;
  `Correspondence` is `Clone`, `LensDistortion` is `Copy + PartialEq + Debug`). Formatting is
  clean; the file is 320 lines.
- The writer's Python copy was compared with `lens.rs`, `homography.rs` and `correspondence.rs`
  line by line, found faithful for the steps that decide these tests, and run again. As written:
  F for the middle room's `k2` 2.28 (6.64 needed), for the bent room's centre 2.17 (4.61 needed).
  With the `k2` guard opened the middle room keeps `k2` -0.0075; with the centre guard opened the
  centre goes to (143.2, 87.6); with the `k1` guard opened the whole room keeps `k1` 0.003.
- The step the copy leaves out, the two 10 % flat-wall gates, was bounded with another throwaway
  script: over the bends tried, the best single plane it found still misses 14.5 % of the whole
  room's cells, 33.6 % of the middle's and 15.1 % of the bent room's. So all three should be
  fitted as rooms.
- The median error is 0.83 to 0.89 sigma where a rule needs under 1.0: the nearest margin.
- The assertions compare exactly, and that is right: a refused term leaves its field untouched,
  so no float noise reaches them, and any kept term, however small, fails them.
- Fixed: the new to-do's title said the noise "can" move the centre; it is a suspicion, so "may".
- Not confirmed: anything in Rust, the red runs included. The lane should open each guard once,
  one at a time, and check that the named test and room go red.

Verdict: ready for the lane

## Proved by the lane

On the fourth crew's integration branch, merged on top of the pull request's tip 8eff8319, built on Linux.

- Stands at: tests pass.
- `cargo nextest run -p lumap-core -p lumap-vision --all-features --no-fail-fast`: 1546 tests run: 1545 passed, 1 failed, 2 skipped; the one failure, `every_reading_s_error_is_honest_on_twelve_drawn_rooms`, also fails on the pull request's tip (the run without the guard, to see the test go red, is still owed).
- Formatting, file lengths and the website's docs check pass on the same tree.
- Not done here: the Windows and macOS builds, and everything under "To check by hand" and "To check on the real rig".
