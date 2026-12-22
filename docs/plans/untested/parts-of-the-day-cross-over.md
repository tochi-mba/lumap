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

## Second reading

Read 2026-12-22 by somebody who did not write it. Not built, not run. The crossing rule was copied
into a script and walked through a whole day in steps of 6 seconds.

**Fixed.** `ambient_sources_at` listed the pieces of the hour itself and of the part that comes, but
the wall is drawn from the part that goes (`from_hour`, just before the crossfade) and the part that
comes. The two differ when a piece's own hours end inside the crossfade, and with *Follow real sun*
on a short winter day with a crossfade longer than a part (parts can be 45 minutes, the crossfade
60). There the piece that goes was drawn and stood still. It now lists what is drawn. New core test
`every_piece_a_crossfade_draws_has_its_source_wanted`
(`cargo nextest run -p lumap-core crossing_tests`), which fails on the first version at 19:57. A
sentence on the short winter part is added to `own-hours-cross-over`.

**Checked.**

- Sources by hour: before the crossfade the part that is on; inside it both; from the boundary on
  the new one. Over midnight, one part alone (it fades to nothing), 0 minutes and an all day piece
  come out right. A source in both parts is in the list twice, and both callers put it in a set, so
  it is polled once. Every branch is run by the two core tests.
- Fewer than before: only a piece that starts and ends inside one crossfade, which is not drawn.
- Film: a film nothing shows keeps its clock going and only stops decoding, so it comes in wherever
  its clock is, not at its start, as it did before. This change only makes it decode from the start
  of the crossfade: two films decode at once for those minutes (5 unless changed, 60 at most). The
  guide does not say that a film is not started again at its hour.
- Light, two pieces on one surface, `t` the share of the crossfade. Normal: `a(1-t)(1-t) + bt`;
  Add: `a(1-t) + bt`; Screen is below Add. None is ever above the brighter of `a` and `b`, so
  there is no flash. Two equal Normal pieces dip to 0.75 half way: the test in `crossing_tests` that
  says the light is steady adds up opacities, not light.
- **Light, with something bright underneath: the sum CAN be above either part alone.** Two dark, solid
  Normal pieces over a bright all day piece let `t(1-t)` of it through, 0.25 at the most half way,
  though either alone covers it. The same goes for a dark layer over a bright piece. It comes and
  goes over the whole crossfade, so it is no flash, and it was so before this change. The guide's
  sentence is true of the two pieces, not of what is under them. No test covers it.
- The rule test: `blue <= before` is a true bound (the share is the same and the scene's light only
  goes down, as nothing is left for this hour). It looks at one frame after the rule and at the
  end, not at the frames between.
- `brightest` is the most of the three channels, as before; all its callers in `ambient_tests.rs`
  mean the same.
- The control is *Day-part crossfade* on screen, labelled by its text; the drag commits once, on
  release. No line of `docs/ordinary-names.txt` has to come or go: the name holds the term
  "crossfade", and "Crossfade parts" was never listed.
- The three new to-dos are well formed and nothing in `todo/` says the same.

**Not confirmed.** Whether the field stays under the pointer after Undo in the UI test, and the exact
numbers of the drawn wall.

**For the lane.** Run the core and session tests above first, then the UI test; run `cargo xtask docs`
for `site/docs`. Nothing here changes how bright anything is drawn, only what is asked to move, but it
is near light and people: look at the wall over a boundary before it lands.

Verdict: ready for the lane, with doubts (a bright piece under two dark ones shows through during a crossfade, as before; the UI test's second drag)
