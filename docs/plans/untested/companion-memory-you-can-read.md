# companion-memory-you-can-read

Written 2026-12-22, not built or run.

## Files changed

- `crates/lumap-core/src/companion/memory.rs` (new): `place_names(&Project) -> Vec<String>`, read only.
- `crates/lumap-core/src/companion/mod.rs`: `pub mod memory;`
- `crates/lumap-app/src/editor/panels/steps/companion_memory_ui.rs` (new): the folded list.
- `crates/lumap-app/src/editor/panels/steps/mod.rs`: `mod companion_memory_ui;`
- `crates/lumap-app/src/editor/panels/steps/companion_ui.rs`: one line, the call under the talk box (992 lines now).
- `crates/lumap-app/src/editor/ui_tests/companion_tests.rs`: one test.
- `docs/interactive/companion.md`: "What it remembers". The lane runs `cargo xtask docs`.
- `todo/companion-memory-you-can-read.md`: rewritten to what is left.

## Tests written

- `companion::memory::tests::every_name_for_a_place_is_listed_and_an_unnamed_room_has_none`:
  `cargo nextest run -p lumap-core every_name_for_a_place_is_listed`
- `the_card_lists_what_the_companion_remembers`:
  `cargo nextest run -p lumap-app the_card_lists_what_the_companion_remembers`

## To check by hand in the app

- Interactive, AI Companion on: *What it remembers (0)* is under the talk box; open, it says how to
  give a surface a name.
- Design, select a surface, type "the shelf" under *Also called*, go back: the count is 1 and the
  line reads `"the shelf" means <surface>`. Undo takes the line away.

## To check on the real rig

- Nothing. The list is on the card only and never on the wall.

## Least sure of

- That the open list stays open when the count in its heading changes (it has a fixed
  `id_salt`; the UI test depends on it).
- That the new row does not push a control another companion UI test clicks out of reach.
- `cargo xtask check-docs`: the docs give the new heading in plain quotes, not italics, because a
  name in italics needs a line in `docs/ordinary-names.txt`, which the first crew holds. When that
  file is free, add `What it remembers` there and set it in italics.

## Left on the to-do

- Left because it is never written first: saving facts, their file, *Forget*, *Forget everything*,
  and the saved *Share my notes with Claude* switch. `settings.rs` and `assistant_tools.rs` were
  not changed.
- "What do you know about me?" needs a new `LocalIntent`, and so an arm in two functions of
  `crates/lumap-core/src/companion/rights.rs` (held by the second crew): `local_intent_right`
  (`=> CompanionRight::DoesIt`) and `local_intent_changes_room` (beside `WhatTimeIsIt`). Not
  written.
- Local rules using the facts.

## Changelog line

The AI Companion card has a list, "What it remembers", of the names and named spots it knows from this show.
