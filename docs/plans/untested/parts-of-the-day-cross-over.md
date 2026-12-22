# One part of the day fades into the next

Written 2026-12-22. Not built, not run.

The crossfade itself was already in the code. Its review said no test names `day_part_crossing`;
one covers it without naming it (`crossing_tests` in `ambient_ops.rs`: both pieces at half, the sum
steady). What was missing: the app only asked for the pictures of the part of the day that goes, so
a moving look or a film of the part that comes stood still until the hour struck. That is fixed, and
the tests the to-do asks for are written through the editor's clock and the drawn wall.

## Files changed

- `crates/lumap-core/src/project/ambient_ops.rs`: new `Project::ambient_sources_at`, and a test
- `crates/lumap-session/src/state/editor_ops.rs`: `poll_sources` uses it, for the wall and for
  *Preview an hour*
- `crates/lumap-session/src/state/ambient.rs`: a comment that said the swap is at once
- `crates/lumap-session/src/state/ambient_tests.rs`, `crates/lumap-app/src/editor/ui_tests/ambient_tests.rs`: tests
- `docs/ambient/day-parts.md`: said the swap is at once, and called the control *Crossfade parts*;
  now *Day-part crossfade*, as on screen. `site/docs` has to be made again (`cargo xtask docs`)
- New to-dos: `own-hours-cross-over`, `rule-hides-a-piece-with-a-fade`, `layers-of-a-piece-keep-moving`

## Tests written

Fail without this change:

- `what_the_coming_part_of_the_day_shows_is_wanted_from_the_start_of_the_crossfade`:
  `cargo nextest run -p lumap-core crossing_tests`
- `the_look_that_comes_moves_while_the_two_parts_cross`:
  `cargo nextest run -p lumap-session the_look_that_comes_moves`

Prove code that was already there, so they should pass without this change too:

- `dusk_crosses_into_evening_with_both_part_way_in_and_never_more_light_than_one`:
  `cargo nextest run -p lumap-session dusk_crosses_into_evening`
- `a_rule_that_hides_the_piece_that_goes_never_brightens_the_crossfade`:
  `cargo nextest run -p lumap-session a_rule_that_hides_the_piece`
- `the_day_part_crossfade_is_set_in_the_card_and_goes_down_to_none`:
  `cargo nextest run -p lumap-app the_day_part_crossfade_is_set`

Worth running beside them, as `brightest` was split: `cargo nextest run -p lumap-session ambient_tests`

## To check by hand in the app

- Ambient, a moving look for Dusk and another for Evening on one surface. *Preview an hour* at
  19:57 (drag *Hour* near 19.95): both are part way in and both move.
- *Day-part crossfade* at 0: at 19.95 only the Dusk look is there.

## To check on the real rig

- A dark room over 20:00 with two moving looks: no flash and no jump on the hour.

## Least sure of

- That a notification sent live reaches the rule in the rule test; the other rule tests send one
  while editing.
- That dragging 40 points on *Day-part crossfade* is one undo step, and that the field stays where
  it was after Undo.
- That Plasma draws a new picture for each time asked; read from a test in `lumap-sources`.
- The light is checked on the CPU renderer with solid colours only.

## Left on the to-do

- A rule that hides a piece still hides it at once. Whether it should fade is a choice (something
  private must go at once), so it is a to-do of its own: `rule-hides-a-piece-with-a-fade`.
- Pieces with hours of their own still cut: `own-hours-cross-over`.
- Nothing here changes the show file, and no line is needed in a held file.

## Changelog line

While one part of the day fades into the next, the look or film that is coming now moves from the start instead of standing still until the hour.
