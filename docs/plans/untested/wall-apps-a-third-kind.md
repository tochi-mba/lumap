# wall-apps-a-third-kind: the shared list

Written 2026-12-22, not built or run. Only the list; no screen reads it.

## Files changed

- `crates/lumap-core/src/library.rs` (new): `Kind`, `Need`, `SolidLight`, `Item`, `all`, `of`.
- `crates/lumap-core/src/lib.rs`: the module and its line in the crate's overview.
- `crates/lumap-session/src/room/tests.rs`: one test.
- `CHANGELOG.md`, `todo/wall-apps-a-third-kind.md`.

## Tests written

`cargo nextest run -p lumap-core --all-features -E 'test(/library::/)'`:

- `everything_built_in_is_on_the_shelves_once`
- `wall_apps_are_paint_and_borrow_a_colour`
- `every_kind_has_words_of_its_own_and_something_on_it`
- `every_name_is_ascii_and_no_two_things_share_one`
- `what_a_thing_needs_is_not_also_what_it_is_better_with`
- `every_film_on_the_shelves_is_in_the_folder`

`cargo nextest run -p lumap-session --all-features -E 'test(/a_room_effect_draws_with_nothing/)'`:

- `a_room_effect_draws_with_nothing_plugged_in_unless_the_library_says_what_it_needs`: draws every
  room effect with no scan and no camera, and holds `Item::needs` to what happened.

Also `cargo clippy -p lumap-core -p lumap-session --all-features --all-targets -- -D warnings`.

## To check by hand in the app

Nothing: no screen reads the list yet.

## To check on the real rig

Nothing yet.

## Least sure of

- The room effect test: Letters, Snow and Marble run are expected to show something within two
  seconds with no scan, and Trace, Shadow fill, Shadow monsters, Kintsugi and Shadow portals
  nothing at all. Kintsugi, Shadow portals and the four nature effects have tests that say so
  already; the rest was read from `render_room_effect`, `physics` and `letters`. If one differs,
  the list's `needs` is what is wrong, not the effect.
- That test draws up to 60 frames of 640 by 360 for each of five blank effects: it may be slow in
  a debug build.
- `better_with` for the widgets (Now playing, Audio scope, Kinetic lyrics: music; Message board: a
  phone), the games (a controller) and the dome (a controller) comes from their descriptions, not
  from their code.
- The names were compared with the panel's rows by a script when this was written. Nothing holds
  the two together until the panel reads the list.
- A compiler or clippy may disagree on: `assert_eq!(by_kind, all())` (a `Vec` with a slice), and
  the `const fn`s that match on types from other modules.

## Left on the to-do

The Library panel, the game launcher, the phone and the Shelf reading the list; the *Wall apps*
pill, section and guide page; whether Wall apps sit in the Library or in Interactive.

## Second reading

Read 2026-12-22 against the source by someone who did not write it. Nothing was built or run.

Checked:
- Names, imports, visibility, derives, `const fn`s, match arms, comparisons in asserts and the
  session test's calls to `render`, `Inputs` and `State`: all resolve at their real types.
  `assert_eq!(by_kind, all())` is fine: `Vec<T>` compares with `&[U]`.
- Every `Tile` the panel draws has one `Item`, and every `Item` has a tile or a game in the
  launcher. The fixed names were read beside content.rs, content_drop.rs, content_widgets.rs,
  bundled_library.rs, screens_picker.rs and room.rs: all the same, in the panel's order. None of
  the names repeats, whatever the case (compared with a script).
- Looks, room widgets, room effects, 3D objects, paint inputs and games come from the core lists
  (`LOOKS` and each `ALL`), names and lines included. Clocks, films, plain lights, test pictures
  and the single tiles are written by hand, because their names live only in the app.
- `needs` against `room.rs`, `shadows.rs`, `light_fx.rs`, `nature.rs` and `pen_position`: right.
- Coverage: every arm of every match is reached by the core tests, the two "not on the shelves"
  answers included.

Fixed: library.rs line 115, `PlayStation` put in backticks (clippy's `doc_markdown` refuses it
bare; the rest of the tree has it so).

Do the tests fail without the change? None compiles without the module, so what matters is
whether each can catch a wrong list:
- `everything_built_in_is_on_the_shelves_once`: yes, for a clock left out, a thing twice, or kinds
  out of order. A single tile (say `Pet`) or a test picture left out of `all` is not caught.
- `wall_apps_are_paint_and_borrow_a_colour`: yes, for a wrong kind or name.
- `every_kind_has_words_of_its_own_and_something_on_it`: yes, for an empty shelf or a label twice.
- `every_name_is_ascii_and_no_two_things_share_one`: yes.
- `what_a_thing_needs_is_not_also_what_it_is_better_with`: yes, by its literal cases.
- `every_film_on_the_shelves_is_in_the_folder`: yes for a wrong file name; not for a new film.
- `a_room_effect_draws_with_nothing_plugged_in_unless_the_library_says_what_it_needs`: yes, it
  draws the real effects. By the source, ten draw within a second or so and stop there; five stay
  blank for 60 frames of 640 by 360, 300 frames in all, a few seconds at most by estimate.

For the lead:
- Nothing holds the fixed names to the panel's until the panel reads the list. A small test in
  lumap-app comparing them would, if the panel change is not next.
- Not in the list, though the module says "every built-in thing": the section *Light on the room's
  edges*, the Spout row under *Live input* and the launcher's own-game-over-Spout tile. None is a
  `Tile` or a `GameKind`; say on the to-do where each belongs.
- `RoomEffect::needs_camera` says Letters, Snow, Bouncing light and Marble run need the camera;
  the list says they are better with one, which is what the drawing code does. The words of
  `needs_camera` should be put right when a screen shows `needs`.
- The CHANGELOG line is true and says nothing on screen changed. It could be left out until
  something does.

Verdict: ready for the lane.
