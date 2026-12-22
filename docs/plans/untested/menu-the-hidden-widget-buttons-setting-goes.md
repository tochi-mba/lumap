# The hidden setting for a widget's menu buttons (menu-the-hidden-widget-buttons-setting-goes)

Written 2026-12-22 by reading. Not built, not run, no test run. No guide page changed, so there are no
site docs to regenerate for it.

What the reading showed: `edit_widget_control_prefs` had no caller in any crate, the phone page's
JavaScript never names the setting, and there is no parameter address, cue or lab action for it. But
the value was read: a show or room file with a hand-written `widget_control_prefs` did change the
order of the buttons. It is now ignored, as the to-do asks. The stored field stays.

## Files changed

- `crates/lumap-session/src/state/spatial_menu.rs`: the getter and the setter are gone.
- `crates/lumap-session/src/state/phone_pointer.rs`: the value is no longer handed down.
- `crates/lumap-core/src/widget_controls.rs`: `deck_for_menu_target` takes no preferences;
  `set_primary_actions`, which only a test called, is gone.
- `crates/lumap-core/src/widget_controls_tests.rs`, `crates/lumap-session/src/state/spatial_menu_tests.rs`.
- `CHANGELOG.md`, `tryout/phone-gyro-pointer-and-wall-inventory.md`, the to-do.

## Tests written

- `cargo nextest run -p lumap-core --all-features -E 'test(/each_kind_keeps_the_buttons_it_has|widget_prefs_and_wall_hud_round_trip/)'`:
  the first writes out every kind's buttons, so a later change to them is seen (it passes before this
  change too). The second is an old test that now fills the stored order in itself, because the setter
  it called is gone; what it checks is the same.
- `cargo nextest run -p lumap-session --all-features -E 'test(/an_order_of_buttons_left_in_a_file_is_ignored/)'`:
  opens two show files, one with a stored order, and compares the menu on the wall and the phone's
  list. It fails without this change.
- Neighbours: `cargo nextest run -p lumap-session --all-features -E 'test(/spatial_menu|phone_pointer|ambient_room/)'`
  and `cargo check -p lumap-control --all-features --tests`.

Not written: the to-do's accessibility-tree test that finds no control for choosing the buttons. There
never was one, so it has no label to look for and could not fail.

## To check by hand in the app

- Open the wall menu on a clock, and the same clock in the phone's *On the walls*: the buttons are
  the ones it had.

## To check on the real rig

- Nothing of its own; the sheet `tryout/phone-gyro-pointer-and-wall-inventory.md` passes over it.

## Least sure of

- That it compiles.
- That opening the test's small show says the same line with and without the stored value: `open_in_as`
  was read, the consents book it asks was not.
- That a menu opens by `open_target` in that show with no camera or controller: read in
  `SpatialMenuRuntime::step`, not run.

## Left on the to-do

The stored field in `ambient-room.toml` and the code that carries it: a file format, and
`state/ambient_room.rs` and `lumap-control/src/web/` belong to another crew.
