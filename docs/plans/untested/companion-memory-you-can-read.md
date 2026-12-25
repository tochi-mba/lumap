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

## Second reading

Read 2026-12-22 by an agent that did not write it. Nothing was compiled or run but `rustfmt --check`
(clean on every changed Rust file), `todo.py check` and `check_site.py` (both pass).

Checked against the source:

- Names, types and visibility: `Surface::nicknames`, `Surface::pins`, `Pin { name, at }`,
  `surface_mut`, `room_surfaces`, `resolve_place`, `set_surface_nicknames`, the `mod` lines, the
  import paths. No struct changed, no new dependency, no held file touched.
- It reads only: `place_names` takes `&Project`, `remembers` takes `&Editor`, and the only thing
  kept is egui's own open or folded state. Nothing is saved, changed, forgotten or sent.
- The list stays open when the count changes: in egui 0.37 `CollapsingHeader` keeps its state under
  `ui.make_persistent_id(id_salt)`, which is the parent's scope id and the salt; the heading's text
  is not in it. "Surface policy (n surfaces)" and "MCP tools (n)" are written the same way.
- The core test by hand: the demo lists wall-left, wall-right, logo, with no names or pins, so the
  four lines come in the order asserted, and "the big wall" is found as wall-left.
- The UI test by hand: the heading's label is its whole text, so the exact labels match; "Nothing
  yet." is on no other panel ("Nothing yet" in `game_dev_ui.rs` has no full stop). It fails without
  the change.
- The new row: the companion UI tests find controls by label and scroll to them; none has a fixed
  position below the talk box.
- `companion_ui.rs` is 992 lines and rustfmt leaves it so.
- The names check: it reads bold and italic phrases and whole string literals. The heading in the
  code holds `{}`, and the two sentences are over seven words, so none is a name; "Also called" and
  "Show notes" are in `docs/ordinary-names.txt` already. Nothing new should be flagged.
- The guide's claims: a named spot is found by name (`resolve_place`, `resolve_pin`), and a
  companion run gets no Co-Pilot notes (`assistant_native.rs`).

Fixed: nothing in the code.

Could not confirm: anything only a build shows.

The lane should watch, in this order:

1. `a_companion_dead_zones_menu_renames_and_deletes_it` (`perform_menu_tests.rs`): its `menu_on`
   waits only 6 frames after scrolling, and the card is one row longer now. If it misses, give that
   helper the 20 and 6 frames `click` uses; the product is not at fault.
2. `the_card_lists_what_the_companion_remembers`.
3. `cargo xtask docs` must be run, or `check-site-docs` fails on a stale page.

Verdict: ready for the lane

## Proved by the lane

On the fourth crew's integration branch, merged on top of the pull request's tip 8eff8319, built on Linux.

- Stands at: tests pass.
- `cargo nextest run -p lumap-core -p lumap-vision --all-features --no-fail-fast`: 1546 tests run: 1545 passed, 1 failed, 2 skipped; the one failure, `every_reading_s_error_is_honest_on_twelve_drawn_rooms`, also fails on the pull request's tip. `cargo nextest run -p lumap-session -p lumap-app --all-features --no-fail-fast`: 3190 tests run: 3156 passed (1 slow), 34 failed, 8 skipped; the same 34 fail on the untouched tip 8eff8319 (34 run: 0 passed, 34 failed), none is this change's. `cargo clippy --workspace --all-targets --all-features -- -D warnings`: finished, no warning.
- Formatting, file lengths and the website's docs check pass on the same tree.
- Not done here: the Windows and macOS builds, and everything under "To check by hand" and "To check on the real rig".
