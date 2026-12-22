# The menu's dead Gyro sensitivity slider goes

Written 2026-12-22. Not built, not run.

Checked in the code: nothing but the slider read or wrote `SpatialMenuConfig::gyro_sensitivity`, beside its
default, its clamp and one test. The pointer sound's `sensitivity` (`spatial_grab_audio.rs`) is another field
and is not touched.

## Files changed

- `crates/lumap-app/src/editor/panels/steps/ambient/menu.rs`: the slider is out of the *Gyro Pointer* tab.
- `crates/lumap-core/src/spatial_menu.rs`: the field, its default and its clamp are out.
- `crates/lumap-app/src/editor/panels/steps/ambient/menu_tests.rs`, `crates/lumap-core/src/spatial_menu_tests.rs`.
- `tryout/phone-gyro-pointer-and-wall-inventory.md`, `tryout/spatial-audio-clocks-soundboard-and-gyro.md`.

For the reviewer: this takes an optional value out of what the show file and the room file hold. No schema
number changes and nothing is migrated: the struct is `#[serde(default)]` without `deny_unknown_fields`, so an
old value is skipped on reading and is gone after the next change to the menu's settings.

## Tests written

- `a_file_with_the_old_gyro_sensitivity_opens_quietly_and_the_value_is_ignored` (new):
  `cargo nextest run -p lumap-core a_file_with_the_old_gyro_sensitivity`
- `kittest_tabs_custom_accent_and_reset_defaults` (one more line: no *Gyro sensitivity*, *Gyro menu anchor*
  still there): `cargo nextest run -p lumap-app kittest_tabs_custom_accent`

## To check by hand in the app

- Ambient, *Wall controls & menus*, *Gyro Pointer*: only *Gyro menu anchor* and the tip are there, and the tab
  has no odd gap.

## To check on the real rig

Nothing: the slider never changed the wall.

## Least sure of

- The room file (`ambient-room.toml`) holds the same struct, so an old value there should be skipped the same
  way. Read, not tested.

## Left on the to-do

- `docs/ordinary-names.txt` is held by the first crew: delete the line `Gyro sensitivity` (line 844 at
  `8f95c5cd`). Until then the names check fails with "is on no page and no screen now: delete it here".

## Changelog line

The menu on the wall no longer has a *Gyro sensitivity* slider: it changed nothing.

## Second reading

By a reader who did not write it, 2026-12-22. Read only: nothing was built or run but `rustfmt --check` and
`todo.py check`. This changes what two saved files hold, so it must be built and tested before it lands.

What was checked:

- No code uses the field any more. It never had a parameter address, so no cue, MIDI map or OSC message can
  name it. It is in no phone, lab or assistant type, no example, no golden case and no check or migration.
- The show file: the table is not a typed field. It is kept as plain TOML in `Project::extra`, and
  `read_spatial_menu_config` reads the type from it. No type on that way has `deny_unknown_fields`.
- The room file: `use_room_file`, `Kept::read`, `toml::from_str` into `RoomAmbient`, whose `spatial_menu` is
  the same type. Neither has `deny_unknown_fields`, so an old file is not taken for a damaged one.

What happens to an old value, exactly (it is meant to go, and nothing ever used it):

- Room file: it is not in the copy `ambient-room.last.toml` made at the next start, and it leaves the room
  file at the next change to the room. No word is said.
- Show file: a save alone KEEPS it, because the table is written back as it was read. It goes when a setting
  of the menu is changed and the show is saved. While it is there it does nothing.
- A show whose only change to the menu was this slider now counts as having no menu settings, so it takes the
  room's, as any show without its own does.

Added: `an_old_room_file_with_gyro_sensitivity_opens_quietly_and_the_value_is_ignored` in
`crates/lumap-session/src/state/spatial_menu_tests.rs` (`ambient_room.rs` is held by the first crew):
`cargo nextest run -p lumap-session an_old_room_file_with_gyro_sensitivity`. Without this
change it fails, as the show file's test does, because 1.6 is then read back as a setting. Later, both fail if
somebody makes these files refuse a key they do not know.

What the lane must watch:

- `cargo xtask check-site-docs` fails until `Gyro sensitivity` (line 844) leaves `docs/ordinary-names.txt`.
  That file is the first crew's, so the line must go in the same landing.
- Run both old-file tests and the kittest before this lands.

Verdict: ready for the lane, with doubts (saved files: build and test first; the names check is red until the
line in `docs/ordinary-names.txt` goes)
