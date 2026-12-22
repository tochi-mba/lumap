# Will it hit the corner?

Written 2026-12-22, not built or run. The path, the timing and the light were tried out in a
throwaway Python copy of the drawing (numbers below); no Rust was compiled.

## Files changed

- `crates/lumap-sources/src/generator/library/will_it_hit_the_corner.rs`: the drawing.
- `crates/lumap-sources/src/generator/library/will_it_hit_the_corner_tests.rs`: its tests.
- `crates/lumap-sources/src/generator/library/mod.rs`: the `mod` line and the arm.
- `crates/lumap-core/src/project/source_types.rs`: `GeneratorKind::WillItHitTheCorner`
  (`will_it_hit_the_corner` in a show file). No `SCHEMA_VERSION` bump: the enum is written by
  name, no old file holds the new name, and nothing about old files reads differently.
- `crates/lumap-core/src/project/generators.rs`: `ALL` (64), category Party, label.
- `crates/lumap-core/src/looks.rs`: the look, last of the Party group.
- `crates/lumap-core/src/looks_tests.rs` (60 looks), `crates/lumap-core/src/project/tests.rs`
  (64 kinds): the two counts.
- `crates/lumap-app/src/editor/ui_tests/looks_tests.rs`: one new test at the end.

No other `match` on `GeneratorKind` needed an arm: every other one has a `_`.

## Tests written

`cargo nextest run -p lumap-sources generator::library::will_it_hit_the_corner`:

- `it_goes_exactly_into_a_corner_at_the_set_time_on_every_shape`: square, door, wide wall and long
  beam, at 1, 4 and 10 minutes, to half a pixel; and lit into the corner as drawn.
- `it_never_leaves_the_surface_and_goes_into_no_corner_in_between`
- `it_nearly_goes_in_several_times_first_and_winces_only_then`
- `it_sets_out_green_from_the_middle_looking_where_it_goes`
- `a_bounce_changes_the_colour_and_not_the_light`
- `no_place_lights_up_more_than_three_times_a_second_even_at_speed_ten`
- `it_is_never_white_and_leaves_the_wall_black`
- `the_corners_light_grows_out_of_it_and_fades_away`
- `it_blinks_on_the_beat_and_the_music_takes_none_of_its_light`
- `it_draws_the_same_every_time_at_any_size_and_any_time`

`cargo nextest run -p lumap-app will_it_hit_the_corner`:

- `will_it_hit_the_corner_goes_on_the_chosen_surface_and_one_undo_takes_it_off`

### The four safety checks

1. **Three rises a second.** The path is laid at 0.28 bounces a second or fewer (whole crossings
   are rounded down; checked at 1, 4 and 10 minutes for shapes up to 15 to 1), so under three a
   second at speed 10, the fastest there is. A place is lit once each time the badge crosses it, and a
   bounce changes only the colour: the five colours all give 0.48 to 0.52 of full light. The
   Python copy, at speed 10 over eight minutes with two corners in them, counted at most 3 rises of
   a tenth of full light in any second, in the worst of 64 places of the picture, on three shapes
   (`flash_tests.rs` asks it only of the worst quarter of them: 1). Music only half closes the eyes
   on a beat; it does not dim or brighten the badge.
2. **White.** No pixel's darkest part passes 200 of 255, and over 85 % of the picture is black.
3. **Eased.** The colour and the face turn over 0.35 s, the light runs out from the corner and
   fades over 6 s, the confetti fades in over 0.4 s. There is no seam: the path is worked out
   from the time itself and simply goes on.
4. **The tests that loop over every look**, and why it should pass:
   - `looks_tests.rs`: has a look, a unique name, label equal to the look's name, a speed over 0, an
     id of letters and dashes; not in the list of looks that come with the music on.
   - `dial_tests.rs`: it has no dial, so the list of three stays as it is.
   - `project/tests.rs`: labels unique, count bumped; the Seasonal list is unchanged.
   - `project/flashing.rs`: no rate of its own, so it is drawn at whatever speed is set.
   - `flash_tests.rs`: see 1.
   - `wall_tests.rs`: 256 square by default; at 12 s and 20 s it only drifts (no jump).
   - `generator/mod.rs`: a pure function; it moves between 1.25 and 2.3 s; every colour goes
     through the tint, so a green tint leaves no red; drawn at the size asked for; silence is the
     same picture. Its cost is one badge and one pass over the picture.
   - `helpers_tests.rs`: told nothing it is `render_live`; without a dial it is passed over.
   - `parity_all_content.rs`: at 64x36 the badge covers about 64 pixels, over the 20 asked for.
   - `ui_tests/looks_tests.rs`: does not loop over looks; the new test is this look's own.

## To check by hand in the app

- Design, Library, "Show every look", Party: the tile, its moving preview and its words.
- Put it on a surface and wait for a corner: two minutes after the show clock's start at speed 1,
  then every four. At speed 10 that is 12 s, then every 24 s.
- The face: it looks where it is going, frowns with its eyes nearly shut at a near miss, and
  opens its mouth when it goes in. On the small preview the face is a pixel or two.
- Tint: white shows the five colours as they are; any other tint colours all of them.
- Move with the music on: it blinks on the beat.
- `cargo test --release -p lumap-sources -- --ignored --nocapture generator_costs`: the ms.

## To check on the real rig

- On a door whose corners were lined up first: does the badge touch both real edges at the
  corner, and does the thin light lie on them?
- Is the badge about a hand wide, and the drift (about 12 cm a second on an 80 cm door) right?
- Are the 1 cm edge light and the confetti bright enough to be seen across the room?

## Least sure of

- **To-do claims found false or not doable as written.**
  - "First colour (default signal green)" cannot be the Tint: every look's colours are multiplied
    by its tint (`every_generator_is_deterministic_and_consistent` insists), so a green tint would
    make all five colours green. The tint is white, and the first colour is a signal green at 80 %.
  - "It starts moving from the middle": only at the show clock's nought. A look put on later joins
    the path where the clock has it.
  - "On a very narrow surface it would bounce many times a second": the badge is sized by the
    surface's short side, so it does not; the bounce rate is held all the same.
  - "Its picture is the badge just short of a corner, wincing": the preview runs on the app's
    clock and cannot be posed; the still for the guide is drawn at 0.7, 2.3 and 4.1 s.
- The dial is not in the app (see below), so the minutes are fixed at four, at speed 1. The
  first corner comes after half of that. At speed 2 they come twice as often.
- The rule of three rises a second is met for a place (an eighth of the picture each way, what
  the flash test measures), not for every single pixel: at speeds far over 2 the dark eyes and
  mouth crossing one pixel can change it more often than that. Whether that is enough is the
  reviewer's call. A limit would go in `project/flashing.rs`, which is not touched here.
- Above 180 beats a minute the blink comes more than three times a second. It is two eyes of
  under a centimetre and a half, half closing.
- The worst place in the Python count was exactly 3, with nothing to spare: if the Rust test
  says 4, slow the path (`BOUNCES`), do not loosen the test.
- `scratch::give_dots` and `hash` are used from two modules down (`super::super`): private items of
  `generator/mod.rs`, visible to a descendant. The `#[path]` test file is meant to resolve beside
  the look's own file.
- That "Undo" once takes back both the new source and the surface, as it does for the other looks.

## Left on the to-do

- **The dial, "Minutes between corners".** It needs `generator/helpers.rs`, which this crew does
  not edit, and a dial that moves nothing must not be shown. The drawing already takes the
  minutes (`bounce`). What is left: in `GeneratorKind::dial`,
  `Self::WillItHitTheCorner => Some(Dial { label: "Minutes between corners", range: (1.0, 10.0), default: 1.0 / 3.0, whole: true })`;
  the kind in the list in `only_some_looks_have_a_dial_a_beginning_or_the_hour`; `draw` taking
  `dial: Option<f32>` and passing `minutes` on; and an arm in `render_tuned`, for `dial: Some(_)`, that
  calls it with a clamped pulse (`library` needs a `pub(super) fn` for that).
- Words that find it in the search (`looks/occasions.rs`: birthday, party, retro, kids). It is found
  by its name, by "party" and by its blurb already.
- The count of looks (59, "fifty-nine") and of patterns (63) in the README, docs and site, which
  `check-docs` compares with the code; the guide's line and still; `CHANGELOG.md`; a try-out card.

## Line for the looks page

**Will it hit the corner?** A smiling badge bounces round inside the edges, just missing the
corners, until every four minutes it goes exactly into one and confetti falls.
