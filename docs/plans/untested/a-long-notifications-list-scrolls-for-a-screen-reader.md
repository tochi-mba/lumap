# A screen reader reaches any app in a long Notifications list: written, not built or run

Written 2026-12-22 without compiling or running anything. The whole to-do.

What was read first: at the commit this was written on, the list was always drawn in its own
scroll area, also for eight apps or fewer, so the page never moved to any row. The "fixed for
eight or fewer" of the to-do is not on this branch, and with this change it is not needed: if it
turns up in a merge, keep the one scroll area. The ids of the choices did not depend on the
number of rows here; those of the plain labels (safety alert sources, *New*) did.

## Files changed

- `crates/lumap-app/src/editor/panels/steps/ambient/notices.rs`: when a row takes an ask to be
  scrolled into view, the list goes to that row and the page goes to where the row will then be,
  in the same frame. Every row has ids of its own, made from the app's key.
- `crates/lumap-app/src/editor/ui_tests/notices_list_tests.rs` (new), one line in `mod.rs`.
- `CHANGELOG.md`, `docs/reference/whats-new/0-16.md`. Site docs not regenerated: run
  `cargo xtask docs`.

## Tests written

`cargo nextest run -p lumap-app --all-features -E 'test(/notices_list_tests/)'`

- `one_ask_brings_any_of_sixty_apps_into_view`: the last, the first and a middle app of sixty, one
  ask each, no filter; then a pointer picks *Words* for it.
- `an_app_keeps_its_ids_while_the_list_is_filtered`: sixty, eleven, one.

To run because their screen changed:
`cargo nextest run -p lumap-app --all-features -E 'test(/notices_tests|ambient_tests|a11y_tests/)'`

## To check by hand in the app

- The list looks as before: rows no further apart, the wheel scrolls the list and then the page.
- With Narrator on and more than ten apps listed, moving through the list keeps the row on screen.

## To check on the real rig

Nothing.

## Least sure of

- The sum in `bring_into_list` follows how egui 0.37 answers a scroll target (it measures by the
  clip rectangle, which is cut by the page's). A newer egui may change that; the first test sees it.
- That a screen reader sends "scroll into view" at all while moving through rows: it is the ask
  this to-do names, and other asks (focus) are not touched.
- An open choice's three options are inside their row, so an ask for one of them also centres the
  row. The menu should follow it.
- That "Program 45" is the only plain label with that text once it is a safety alert source.

## Left on the to-do

Nothing, once the tests pass.
