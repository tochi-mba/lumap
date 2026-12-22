# Will it hit the corner?

Written 2026-12-22, not built or run. The path, the timing and the light were tried out in
throwaway copies of the drawing in Python and C (numbers below); no Rust was compiled. Read twice
since; the sections above "Second reading" have been brought up to what the code is now.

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
  beam, at every whole minute from 1 to 10, to half a pixel; and lit into the corner as drawn.
- `it_never_leaves_the_surface_and_goes_into_no_corner_in_between`
- `it_nearly_goes_in_several_times_first_and_winces_only_then`
- `it_sets_out_green_from_the_middle_looking_where_it_goes`
- `a_bounce_changes_the_colour_and_not_the_light`
- `its_face_is_another_colour_and_no_tint_makes_it_or_a_bounce_another_light`
- `no_place_lights_up_more_than_twice_a_second_even_at_speed_ten`
- `no_pixel_lights_up_more_than_three_times_a_second_under_any_tint_or_beat`
- `the_dial_dragged_from_end_to_end_while_it_runs_does_not_flash`
- `the_dial_sets_the_minutes_from_one_corner_to_the_next`
- `it_is_never_white_and_leaves_the_wall_black`
- `the_corners_light_grows_out_of_it_and_fades_away`
- `it_blinks_on_the_beat_and_the_music_takes_none_of_its_light`
- `it_draws_the_same_every_time_at_any_size_and_any_time`

`cargo nextest run -p lumap-app will_it_hit_the_corner`:

- `will_it_hit_the_corner_goes_on_the_chosen_surface_and_one_undo_takes_it_off`

### The four safety checks

1. **Three rises a second.** The path is laid at 0.2 bounces a second or fewer (whole crossings
   are rounded down), so two a second at speed 10, the fastest there is. A place is lit once each
   time the badge crosses it. The badge's colours and its face's all give the same light within a
   tenth of full light, under any tint, so a bounce, the face and a beat change the hue only. The
   counts are under "Third reading".
2. **White.** No pixel's darkest part passes 200 of 255, and over 85 % of the picture is black.
3. **Eased.** The colour and the face turn over 0.35 s, the light runs out from the corner and
   fades over 6 s, the confetti fades in over 1 s. It sets out dim and comes up over 2 s. There
   is no seam: the path is worked out from the time itself and simply goes on.
4. **The tests that loop over every look**, and why it should pass:
   - `looks_tests.rs`: has a look, a unique name, label equal to the look's name, a speed over 0, an
     id of letters and dashes; not in the list of looks that come with the music on.
   - `dial_tests.rs`: it has a dial, so the list there names four.
   - `project/tests.rs`: labels unique, count bumped; the Seasonal list is unchanged.
   - `project/flashing.rs`: no rate of its own, so it is drawn at whatever speed is set.
   - `flash_tests.rs`: see 1.
   - `wall_tests.rs`: 256 square by default; at 12 s and 20 s it only drifts (no jump).
   - `generator/mod.rs`: a pure function; it moves between 1.25 and 2.3 s; every colour goes
     through the tint, so a green tint leaves no red; drawn at the size asked for; silence is the
     same picture. Its cost is one badge and one pass over the picture.
   - `helpers_tests.rs`: told nothing it is `render_live`; its dial at the default is the same picture.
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
- Is the badge about a hand wide, and the drift (about 9 cm a second on an 80 cm door) right?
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
- The dial's minutes are at speed 1: at speed 2 the corners come twice as often. The first comes
  after half of that time.
- Above 180 beats a minute the blink comes more than three times a second. It is the two eyes half
  closing, and changes their hue, not (by a tenth) their light.
- `scratch::give_dots` and `hash` are used from two modules down (`super::super`): private items of
  `generator/mod.rs`, visible to a descendant. The `#[path]` test file is meant to resolve beside
  the look's own file.
- That "Undo" once takes back both the new source and the surface, as it does for the other looks.

## Left on the to-do

- Words that find it in the search (`looks/occasions.rs`: birthday, party, retro, kids). It is found
  by its name, by "party" and by its blurb already.
- The count of looks (59, "fifty-nine") and of patterns (63) in the README, docs and site, which
  `check-docs` compares with the code; the guide's line and still; `CHANGELOG.md`; a try-out card.

## Line for the looks page

**Will it hit the corner?** A smiling badge bounces round inside the edges, just missing the
corners, until every four minutes it goes exactly into one and confetti falls.

## Second reading

Read 2026-12-22 by someone who did not write it. Nothing was compiled or run in Rust; the numbers
are from a Python copy of the drawing. Where this section and the ones above disagree, this one
is right: the path is slower, the face is not dark, and the dial is wired. What it says of
tints and the beat was corrected by the third reading.

**Changed, in `library/will_it_hit_the_corner.rs` unless said otherwise**

- `BOUNCES` 0.28 to 0.2 a second. A crossing of a square now takes about 9 s at speed 1, of a door's
  width about 7 s.
- The badge's rim is soft (`RIM`, 0.06 of the short side; it was one hard pixel). Its own edge still
  goes exactly into the corner, but its light comes up over the first 5 cm of an 80 cm door.
- The eyes and mouth are another hue of nearly the same light (`FACES`); they were nearly black.
  Dark, they took an eighth of full light from a place they crossed, and blinked a pixel up to 7
  times a second.
- It sets out dim (35 %, which is under a tenth of full light) and comes up over `WAKE`, 2 s.
- The confetti comes up over 1 s, not 0.4 s.
- The dial, "Minutes between corners" (1 to 10, whole, 4 by default): `GeneratorKind::dial` and
  `dial_sets_its_length` in `project/generators.rs`, `render_dialled` in `library/mod.rs`, `draw`
  takes `dial`. Moving it starts the look again in the middle, dim, where it waits until the dial
  is still.
- Tests: one on the face's light,
  `the_dial_dragged_from_end_to_end_while_it_runs_does_not_flash` (30 steps in a second through
  `FrameSource::configure` at speed 10, then a step every 0.6 s),
  `the_dial_sets_the_minutes_from_one_corner_to_the_next`; the flash test is now held to 2 a second
  and renamed `no_place_lights_up_more_than_twice_a_second_even_at_speed_ten`;
  `the_corner_dial_counts_whole_minutes_and_starts_at_four` and the list in `project/dial_tests.rs`
  (`cargo nextest run -p lumap-core dial`).

**The four checks**

1. FLASH. The app's top speed is 10 (`params.rs` clamps to it, and `safe_speed` holds it). A place is
   1/64 of the picture, sixteen times smaller than what `flash_tests.rs` counts. At speed 10 the worst
   place rises 2 times a second (square, door, wide wall; white, green and red tint; 8 minutes of the
   look with two corners; and at every offset of the places through one four-minute round, white and
   green). It was 3. One pixel, which the app's rule does not count, rises at most 3 times a second at
   a white tint on copies 32 to 56 pixels wide, corner and confetti included. (It was 4 under a green
   tint, and the beat under a strong tint was a flash: see the third reading.)
   Dragging the dial: 2. No arm was added to `project/flashing.rs`.
2. WHITE. No colour has all its parts high; `it_is_never_white_and_leaves_the_wall_black` asserts it.
3. EASING. It comes up from dim; colour and face turn over 0.35 s; the edge light runs out from the
   corner and fades, the confetti comes up over 1 s and fades, both in 6 s at speed 1. At speed 10 all
   of that is ten times shorter (confetti up in 0.1 s), once a round (6 s at the least), and covers
   about 3 % of a square. The path never comes round to a seam.
4. LOOPS. Each test that loops over every look or kind was read against it: names, labels, id
   (`look-will-it-hit-the-corner`, shared with nothing), 64 kinds, 60 looks, tint, sizes, the seams at
   12 and 20 s, the parity test at 64x36 (dim at 0 s, but well over its 4 of 255 on about 50 pixels),
   the dial at its default (4.0 after rounding, the same picture). No test counts the Party group.

**The corner.** The path is whole crossings from the middle, both odd, so half way through a round both
are whole and the badge is exactly at an end of each. The test allows 0.501 of a pixel and the badge
is drawn half a pixel in, so a miss by one pixel fails it. Other corners are missed by 1.7 pixels or
more at 256 wide (10 minutes), 4.4 or more at the default.

**What a build is most likely to reject.** The counts and `ALL` after the lane's merges; formatting in
`library/mod.rs` after other arms join; clippy on `bounce`'s and `turning`'s closures. Then
`it_draws_the_same_every_time_at_any_size_and_any_time` at 2x2.

**To look at in the app and on the wall.** Whether the coloured face reads from across the room, and
under a strong tint; whether the soft rim still looks like a hit in the corner; whether the slower
path is still fun to watch.

Verdict: ready for the proving lane, once a third agent has read the dial's lines and the drag test.

## Third reading

Read 2026-12-22 by someone who wrote neither part. Nothing was compiled or run in Rust; the numbers
are from a new C copy of the drawing, written from the Rust.

**A fault found and changed: a strong tint brought flashes back.** The colours were matched in light
under a white tint only. A tint takes far more light from one hue than from another, so

- the face stood up to 0.26 of full light from the badge under pure green (0.19 red, 0.20 cyan, 0.15
  a warm white), and a bounce changed the light of the whole badge by up to 0.21;
- a pixel rose 4 times a second at speed 10 under green, red, cyan, yellow and a warm white, on every
  shape but the long beam;
- the beat could blink the eyes by that 0.26: with a hit on every other picture, 8 rises a second
  under green, at any speed. The claim "under a tenth at any tempo" held for white only.

Now `bounce` passes both colours through `even`, which draws a colour towards a grey of the same light
until the two, tinted, are within `APART` (0.03 of full light) of each other. Computed over 9,261 tints,
all through a turn and the soft edge of an eye: face and badge at most 0.086 apart, the badge's colours
at most 0.073. A white tint leaves the colours as they are. Three of `FACES` were made a little lighter
(0.44 to 0.46 of full light, now 0.48) so that this holds for them too. Under a pure tint the badge is
plain and its face a shade of the same hue: it could not be another hue there anyway.

**Counts, new code** (30 pictures a second; nine tints from white to pure red, green and blue and a dim
grey; square, door, wide wall and long beam or a larger square; speed 10 and -10; eight minutes of the
look with two corners): one pixel at most 3, a place (1/64 of the picture) at most 2. The same with a
hit on every other picture. The app itself holds the speed to 0 to 10.

**The dial.** `configure` holds the look at its beginning until the dial has been still for half a
second. That beginning gives at most 0.056 of full light in the badge's brightest colour at a white
tint, so setting out is no rise of a tenth, and coming up after it is one, at most twice a second. A
drag of a step a picture, every other picture, and every 0.53 and 0.57 s, in the copy: one pixel at
most 3, a place 2. The test drags 30 steps in one second through `FrameSource::configure`, then slowly.

**The corner.** For every whole minute from 1 to 10, on the four shapes of the tests and 196 others of
64 to 763 pixels a side: both crossing counts odd with no common factor, never over 0.2 bounces a second,
and the badge exactly half a pixel off at the corner. The nearest other miss is 1.7 pixels. The tests
now take every whole minute, not three of them.

**Confetti at speed 10** comes up in 0.1 s over about 3 % of a square, once a round: one rise, in few
places. Fine by the counts above.

**Not settled here.** `/source/<id>/restart` is accepted for every look, and has no half-second wait
as the dial has. Sent many times a second to this look at a high speed, each would start it dim and
let it come up: more than three rises a second on the badge's place. The app shows no Start again
for this look, so it takes OSC or a mapped control. It belongs to `generator/mod.rs`, not to this look.

**Tests changed.** The face's test now asks it of nine tints and of the bounce too
(`its_face_is_another_colour_and_no_tint_makes_it_or_a_bounce_another_light`);
`no_pixel_lights_up_more_than_three_times_a_second_under_any_tint_or_beat` is new and, by the copy,
gives 8 on the code before.

**Least sure of.** Whether the face reads under a strong tint (it is 0.06 of full light from the badge
there), and across the room at all: look at it on the wall.

Verdict: ready for the proving lane.
