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
