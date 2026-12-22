# Who lives in the wardrobe (a new look)

Written 2026-12-22 by reading. **Not built, not run, and nobody has looked at a picture of it.**

It covers all three parts the to-do splits into, because the first alone (still residents) would
fail `every_generator_is_deterministic_and_consistent`, which asks every look to move, and the
others are small once the rooms exist: rooms, furniture and lamps by the hour; residents who
sway and bob, and the broom on every fourth beat; ten rooms on a wide front, and the cat.

## Files changed

- `crates/lumap-sources/src/generator/library/who_lives_in_the_wardrobe.rs` (new): the drawing.
- `crates/lumap-sources/src/generator/library/who_lives_in_the_wardrobe_tests.rs` (new): its tests.
- `crates/lumap-sources/src/generator/library/mod.rs`: the `mod` line, the arm in `render`, and
  the first arm in `render_told` (the match the comment there asked for).
- `crates/lumap-core/src/project/source_types.rs`: `GeneratorKind::WhoLivesInTheWardrobe`.
- `crates/lumap-core/src/project/generators.rs`: `ALL` (64), category Facade, label, `cycle`
  (16 s, 32 beats), `dial` (the arm of Window light, shared), `knows_the_hour`.
- `crates/lumap-core/src/project/flashing.rs`: a rate of 0.5 a second (the broom), see below.
- `crates/lumap-core/src/looks.rs`: one `Look`, at the end of the Facade group.
- `crates/lumap-core/src/looks/occasions.rs`: found by "kids", "children", "playroom".
- Counts and lists that pin the above: `looks_tests.rs` (60, and the list of looks that move with
  the music), `project/tests.rs` (64), `project/dial_tests.rs` (dials, and who knows the hour).
- `crates/lumap-app/src/editor/ui_tests/looks_tests.rs`: one new test.

No `SCHEMA_VERSION` bump: a kind is saved by its name in snake case
(`who_lives_in_the_wardrobe`), and no older file has it.

### The four safety checks

1. **Rises.** No lamp answers the music or the look's speed: `lamp` takes only the room and the
   hour, and a room has at most two lit spells a day. What moves is dark and small, and is slow:
   a sway every 4 s, an arm every 8 s, the broom every 2 s at speed 1. The broom is the quickest,
   so the kind is given a rate of 0.5 in `flashing.rs`. That holds the look at speed 6 at most
   (3 a second) and a round at 8 beats at least, whatever is asked for. The bob is once a beat, by
   the tempo and not by the speed. Above 180 beats a minute that is over three a second for the
   edge of a silhouette, a few pixels; it is not a change of light in any place of the picture.
2. **White.** The lamp disc is 0.85 at most and a wall 0.66; walls between rooms are 0.05.
3. **Easing.** A lamp fades over half a second of the show's clock and its resident goes with it.
   The broom and standing up are eased. Everything repeats in 16 s, the cat included, which walks
   in from beyond one edge and off beyond the other. **One exception:** dragging the dial, or a
   clock that is set, moves the hour by minutes at a step, so a lamp it passes changes at once.
   Each room does so at most twice from end to end.
4. **Tests that loop over every look**, and why this one should pass:
   - `looks_tests.rs`: unique name, blurb, has a look, label is the look's name; in the party list.
   - `project/dial_tests.rs`: default 0 in range, plain label; listed. `project/tests.rs`: 64.
   - `flashing.rs` tests: safe at 1.2 and faster; 32 beats is over the least of 8.
   - `flash_tests.rs`: drawn untold (evening), so no lamp changes; see 1.
   - `wall_tests.rs`: native size 256 by 256; nothing jumps at 12 s or 20 s.
   - `generator/mod.rs`: the sway changes bytes at 32 by 32; quiet music draws the same picture;
     tint and alpha go through `Canvas::paint`; any size.
   - `generator/looks.rs` and `illusions.rs`: drawn by the library, not there.
   - `parity_all_content.rs`: goes through `LOOKS`; lit, so not blank.
   - the app's `ui_tests/looks_tests.rs` does not loop; it has its own test.

## Tests written

`cargo nextest run -p lumap-sources generator::library::who_lives_in_the_wardrobe` runs:

- `eight_in_the_morning_eight_at_night_and_three_are_plainly_different`
- `an_empty_room_is_never_lit_and_a_lit_one_has_somebody_in_it` (every half hour, three shapes)
- `at_three_one_window_is_lit_and_the_cat_walks_the_roof`
- `a_lamp_takes_half_a_second_and_no_two_change_together`
- `the_floors_bob_to_the_music_and_the_man_downstairs_bangs_on_every_fourth_beat`
- `nowhere_does_it_brighten_more_than_three_times_a_second` (every place, not a quarter of them)
- `dragging_the_time_of_day_from_end_to_end_in_a_second_is_no_flash`
- `no_part_is_white_and_only_the_lamps_come_near`
- `a_round_ends_where_it_began`
- `the_dial_holds_an_hour_at_its_start_it_follows_the_clock_and_untold_it_is_evening`
- `a_front_of_any_shape_has_ten_rooms_at_most_and_people_big_enough_to_read`

`cargo nextest run -p lumap-app who_lives_in_the_wardrobe_goes_on_the_chosen_surface_and_one_undo_takes_it_off`

Existing tests that must still pass: `cargo nextest run -p lumap-core`,
`cargo nextest run -p lumap-sources generator`, `cargo nextest run -p lumap-render`.
The cost: `cargo test --release -p lumap-sources -- --ignored --nocapture generator_costs`.

## To check by hand in the app

- Look at it first: do the people read as people? Every position was worked out on paper.
- Design, Library, "Who lives in the wardrobe" on a tall, a square and a wide surface: 4 rooms in
  a column, 2 by 2, and 2 rows of 5.
- "Time of day, 0 follows the clock" at 8, 20 and 3. At 3 the cat walks the roof.
- Play a song the show maker has listened to: the broom meets the ceiling on every fourth beat,
  and the bob comes down on the beat. Stop it: the man sits down again and reads.

## To check on the real rig

- On a wardrobe door at 3 m: are the figures at least 25 projector pixels tall, and do they read?
- Are the dim walls between the rooms (0.05) seen at all, or lost in the projector's black?
- Is the cat bright enough, and does the empty strip over the roof look right on a real door?

## Least sure of

- How it looks. Nobody has seen it, the furniture above all.
- "Every fourth beat" is kept only when lumap knows where the song is (Keep the beat, on as it
  comes). `AudioPulse` has no count of beats, so with music it only hears, the broom goes up every
  two seconds at speed 1, beside the beat.
- Set faster than 2, the look hears the music softly (`AudioPulse::softened`, for any kind over
  one a second), so the residents all but stop dancing. The to-do asks for 0.5 to 2.
- Set over 6, the speed setting warns that the look "would flash". For a broom that is strong
  wording, but the rate is also what stops a short cycle of beats from running it too fast.
- The to-do wanted rooms baked. They are drawn again each frame: one wash a pixel and about a
  dozen small shapes a room. Not measured. If it is over 8 ms, keep the washed rooms.
- The numbers in the tests that depend on the picture (a person darker than 20 of 255, the
  ceiling under 30 with the broom on it) were worked out by hand.
- Code a compiler or clippy might stop at: closures that take `self.lit` while `self.c` was copied
  out (`Pen::limb`, `Pen::block`, `wash`), and `hours`, whose arms are arrays of different lengths
  returned as one slice type.
- `window::hour_for` is used from here, so a change to how Window light holds an hour changes this.
- In the first moments after a start lumap does not know the time zone yet (`show_hour` takes
  UTC), so some lamps may change at once when it does.

### What the to-do says that is not so

- "The hour decides ... asleep": a sleeper is a dark room here, not a figure.
- "On a small or soft surface fewer, larger rooms are drawn": a look is told its surface's shape
  and never its size, so it cannot know. Rooms go by shape alone.
- "The broom goes up on every fourth" beat, from "the beat count": there is no such count in the
  pulse. The song's place gives one, through `cycle`.
- "59 looks" and "`mod.rs` there is 924 lines" are out of date with the groundwork.

## Left on the to-do

- The proof: build, tests, the cost, the still for the guide (`render_look_previews`).
- A try-out card in `tryout/` for the three questions above.
- The docs and counts below, and the to-do's own list of pages.
- A figure asleep in a dark room, if it is still wanted once the house has been seen.

## Line for the looks page

**Who lives in the wardrobe**: the front of a wardrobe cut away, with small people cooking,
reading and bathing inside at the time it really is, and one of them cross about the music.

## Lines the lane must add

- Glossary (`docs/terms.json`): "Who lives in the wardrobe": "A look that cuts away the front of a
  wardrobe or a door and shows small people living inside, on your time."
- Dial label: "Time of day, 0 follows the clock" (the same words as Window light's).
- `CHANGELOG.md`: a new look, Who lives in the wardrobe: small people live inside a wardrobe, a
  door or a cupboard front on your time, and dance when music plays.
- The counts: this adds one look and one generator.
