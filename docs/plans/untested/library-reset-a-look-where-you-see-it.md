# library-reset-a-look-where-you-see-it

Written 2026-12-22, not built, not run. Only `rustfmt` has read the code. The tile's menu only.

## Files changed

- `crates/lumap-app/src/editor/panels/source_settings.rs`: the button and what it does are two functions,
  `reset_look_button` and `reset_look`, so the settings and the menu share them. Greyed out in a live show.
- `crates/lumap-app/src/editor/panels/steps/library_menu.rs`: the entry, under *Inspect settings...*.
- `CHANGELOG.md`, `docs/design/looks.md`, `docs/design/library.md`, `docs/reference/whats-new/0-16.md`. Site
  docs not regenerated: run `cargo xtask docs`.

## Tests written

`cargo nextest run -p lumap-app --all-features -E 'test(/library_menu/)'`

- `a_looks_menu_resets_it_in_one_undo_step_and_waits_while_there_is_nothing_to_reset` (through the real menu)
- `a_look_is_not_reset_during_a_live_show` (the editor is not drawn during a show, so this one hands the
  menu's pick to `LibraryMenu::apply`)

Neighbours: `cargo nextest run -p lumap-app --all-features -E 'test(/looks_tests|disabled_reason|content_tests|every_control|a11y/)'`

## To check by hand in the app

1. Put *Campfire* on a surface, change its tint and speed, right-click its tile: *Reset this look* gives the
   look back, the status line says so, and one `Ctrl+Z` brings your settings back.
2. Open the menu again: the entry is grey and says why. On a look that is not in the show it says to put it on
   a surface first.
3. The menu of a photo, a widget or *White* does not have the entry.

## To check on the real rig

- Nothing new: the wall changes as it does from the button in the settings.

## Least sure of

- That it compiles: names and signatures were read, not checked by the compiler.
- The test finds the menu's entry as the last one with its label, as `item` does, and expects its tooltip six
  frames after the pointer comes to rest, as `disabled_reason_tests` does; there it was a menu too.
- *Undo* is found by its label in the top bar while no menu is open.

## Left on the to-do

- The phone's button: `crates/lumap-control/src/web/` was another crew's. It needs a new thing a phone may ask
  for, so it is not written-first work.
- The soft change on the wall.
