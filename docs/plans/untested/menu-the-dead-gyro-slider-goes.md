# The Gyro sensitivity slider that did nothing is gone (menu-the-dead-gyro-slider-goes)

Written 2026-12-22 by reading. Not built, not run, no test run. Site docs not regenerated.

Read first: `gyro_sensitivity` was used in the slider, in its own default and clamp
(`crates/lumap-core/src/spatial_menu.rs`) and in one round-trip test. No other crate, phone script,
parameter address, cue or lab action names it.

## Files changed

- `crates/lumap-app/src/editor/panels/steps/ambient/menu.rs`: the slider's row is taken out.
- `crates/lumap-app/src/editor/panels/steps/ambient/menu_tests.rs`: one new test.
- `CHANGELOG.md`, `docs/reference/whats-new/0-16.md` (a new 0.16.1 heading), two try-out sheets.

## Tests written

- `cargo nextest run -p lumap-app --all-features -E 'test(/a_show_that_kept_a_gyro_sensitivity_opens/)'`:
  a show file with the old value opens with nothing put right, the *Gyro Pointer* tab has no
  *Gyro sensitivity*, and *Gyro menu anchor* is still there. It fails while the slider is there.
- The neighbours: `cargo nextest run -p lumap-app --all-features -E 'test(/ambient::menu::tests/)'`

## To check by hand in the app

- Ambient, **Wall controls & menus**, the *Gyro Pointer* tab: only *Gyro menu anchor* and the tip.

## To check on the real rig

- Nothing new: the pointer moves as before.

## Least sure of

- That it compiles.
- `docs/ordinary-names.txt` still lists *Gyro sensitivity*. The check should accept it, because the
  0.16 notes name it in italics; `cargo xtask check-site-docs` tells. `cargo xtask docs` first.
- Other writers may add their own 0.16.1 heading to the 0.16 notes: keep one.

## Left on the to-do

- The stored field `gyro_sensitivity`: it is part of the show file, so it is not written first.
