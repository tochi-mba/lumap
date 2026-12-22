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

## Second reading

2026-12-22, by an agent that did not write it. Read only: nothing was built or run; `rustfmt --check` is clean.

Checked:
- The slider was dead. In all crates, the phone page's scripts and the docs, `gyro_sensitivity` of the menu is
  only declared, defaulted and clamped (`spatial_menu.rs:401`, `:434`, `:478`) and set in one round-trip test. No
  parameter address, cue, OSC, MIDI or lab action names it. `is_empty` and `==` see it as part of the whole
  struct: a value other than 1.0 makes a show count as having its own menu settings. The like-named helpers in
  `spatial_grab_audio.rs` belong to the pointer's sound, which works.
- Old files. The field and the struct's `#[serde(default)]` are untouched. A show keeps `[spatial_menu]` whole in
  `Project::extra` (`spatial_menu.rs:838`) and saves it as it was; `parts_lost` finds it unchanged and names nothing.
  `ambient-room.toml` holds the typed struct, which still has the field.
- As a compiler: `finish_drag` and `edit_spatial_menu_config_live` keep other users in `menu.rs`; the closure still
  ends in a statement; the test's names and signatures exist, `tempfile` is a dependency, unwrap is allowed there.
- The test fails without the change (the label and the slider both carry the name). It is not empty: *Gyro menu
  anchor* must be there, so the right tab is open, and `enabled` is true only if the table was read. Its
  `put_right.is_empty()` proves little, because the repair does not look inside `extra`.

Fixed: the to-do said the next save drops the old value. A show keeps it until a menu setting is changed.

Doubts:
- The test does not save again; that rests on `Project::to_toml`, which this change does not touch.
- `check-docs` wants every italic name to be a string in the code. *Gyro sensitivity* is one now only in
  `menu_tests.rs:81`: whoever deletes that line has to change the notes and the changelog too.
- The other change of this day, `sound-the-dead-pin-chime-box-goes`, adds its line at the same places in
  `CHANGELOG.md` and the 0.16 notes: the second merge conflicts. Keep both lines under one heading.

Nothing here is of the never-written-first kind; the stored field, left on the to-do, is.

Verdict: ready to build.
