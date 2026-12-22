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

## Second reading

Read 2026-12-22 by a reviewer who did not write it. Read only: nothing was built or run, apart from
`rustfmt --check --edition 2021` on the three Rust files (clean) and `scripts/todo.py check` (well formed).

**Checked**

- *The same reset.* Settings and menu both call `reset_look_button` and `reset_look`. What is reset still comes
  from `looks::reset`, which this change does not touch: colour, speed, answer to the music, beats per cycle and
  the dial go back; the pattern and the restart count stay. No field differs from before. The kind is now read
  from the show at the press instead of from the panel's copy, which is the same value or a fresher one.
- *One undo step.* One `edit_source` call: one named push and a commit, as before.
- *In a live show.* The refusal is in the session (`editor_ops.rs:462`), not only in the button. `frame.rs` draws
  `live_frame` instead of the editor while `show_mode` is on, so neither the menu nor the settings button is on
  screen then: greying them is a second guard nobody sees, with the words neighbours use (`missing::in_show`).
  The one test that presses the settings button (`looks_tests.rs:128`) is not in a show.
- *The live test.* Handing the pick to `LibraryMenu::apply` is fair, as there is no menu to drive in a show.
  `apply` and `reset_look` do not look at `show_mode` before the edit, so the test does prove the session's
  refusal. It does not prove the greyed button.
- *As a compiler.* Names, visibility, borrows, imports, the one `match` on `Pick`, and the test helpers all exist
  and fit. Files are 575, 868 and 233 lines.
- *The entry.* Its name is its label, *Reset this look*; each greyed state has its reason on the same expression,
  which `every_control_that_can_be_greyed_out_says_why` looks for.
- Not of the never-written-first kind: it uses undo and the live lock and changes neither.

**Fixed**: nothing needed it.

**Doubts**

- `source_settings.rs:408` says the reset is refused "like any edit" in a live show. `edit_source` lets an
  ambient piece's own content be restyled live while no show has the room, so for that content only the greyed
  button holds it. Nothing draws the button live today. It matters when the phone gets its button: decide there.
- The greyed reason comes up on hover only, so a screen reader does not hear it. Every entry of this menu is so;
  `missing::waiting` would say it.
- The site's pages for `looks.md`, `library.md` and `0-16.md` are stale until `cargo xtask docs` is run.
- Other branches add a 0.16.1 heading at the same line of `0-16.md`, some as `## 0.16.1`: join them when merging.

**Verdict: ready to build.**
