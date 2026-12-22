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
