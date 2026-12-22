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

## Second reading

Read 2026-12-22 against the source by an agent that did not write it. Nothing was built or run except
`rustfmt --check` (clean).

**Is ignoring the value what was asked?** Yes, in so many words: "A file that still holds the old value
opens with no error and no warning, and the value is ignored."

**Could lumap ever have written it?** No: only a file edited by hand can hold it. This checkout is
shallow, so a full clone was searched. The field, its setter and `set_primary_actions` all came in one
commit (`ce04a92f`, 2026-12-18), and in no commit since does anything but a test call either.
`write_widget_control_prefs` has two callers: that setter, and `RoomAmbient::apply_to`
(`state/ambient_room.rs:264`), which only copies on a value already in the room file; `capture` reads it
only from the open show. No parameter address, cue, OSC, MIDI, lab or phone route sets it, and no page
of `lumap-control/assets` names it.

**Old files.** `WidgetControlPrefs`, `RoomAmbient::widget_control_prefs` and the key in `Project::extra`
are declared as before, so a show and `ambient-room.toml` open, are not set aside as damaged, and keep
the value when saved.

**The compiler's view.** `lumap_core`'s `deck_for_menu_target` is called at four places in
`phone_pointer.rs` and one in `spatial_menu.rs`, all changed; the calls at `spatial_menu.rs:410`, `:413`
and `:437` are to the editor's own method, whose signature is the same. `set_primary_actions` has no
user left. `lumap-control/src/web/second_screen.rs` is untouched and still compiles by reading: it uses
`WidgetControlDeck::for_kind` and `WidgetControlPrefs::default()`, and neither changed. No import is
left unused.

**The tests.** The session test opens files on disk and fails without the change, on the phone's list
and on the wall's menu. `each_kind_keeps_the_buttons_it_has` was checked by hand against
`build_primary`, `build_widget_primary` and `build_arrange`: all twelve kinds agree. It guards the
buttons and, as its writer says, passes without the change too. The two worries under "Least sure of"
hold by reading: the status of a good open is `ready`, with no path in it, and `step` opens the menu on
`open_target` with no camera or controller.

**Fixed:** nothing needed it.

**Doubts**

- `apply_prefs_order` (`widget_controls_deck.rs:233`) now only ever gets an order from a test, and
  `_widget_prefs` (`spatial_menu.rs:75`) was unused before. Both are on the to-do, with the field.
- No test opens a room file that holds the value. Its type is unchanged, so this is not a fault of
  the change, but one should come with the next part.

**Verdict: ready to build, with a condition.** What a stored value means changes, which is of the
never-written-first class (the show file's format). So the lane must compile it, `lumap-control`
included, and see the tests under "Tests written" pass, the old-file test above all, **before** it
lands, not after.
