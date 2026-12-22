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
- `crates/lumap-core/src/looks.rs`: one `Look`, at the end of the Facade group.
- `crates/lumap-core/src/looks/occasions.rs`: found by "kids", "children", "playroom".
- Counts and lists that pin the above: `looks_tests.rs` (60, and the list of looks that move with
  the music), `project/tests.rs` (64), `project/dial_tests.rs` (dials, and who knows the hour).
- `crates/lumap-app/src/editor/ui_tests/looks_tests.rs`: one new test.

No `SCHEMA_VERSION` bump: a kind is saved by its name in snake case
(`who_lives_in_the_wardrobe`), and no older file has it.

### The four safety checks

1. **Rises.** (Rewritten by the second reader.) The house is lit so low that no place of the
   picture (a sixty-fourth) ever gives a tenth of full light, so none can rise by a tenth: not at
   any speed, to any music, at a jump of the song, or when a dial or a clock switches lamps at a
   step. It needs no arm in `flashing.rs` and has none. See "Second reading".
2. **White.** The lamp disc is 0.7 at most and a wall 0.34; walls between rooms are 0.05.
3. **Easing.** A lamp fades over half a second of the show's clock and its resident goes with it.
   The broom and standing up are eased. Everything repeats in 16 s, the cat included, which walks
   in from beyond one edge and off beyond the other. **One exception:** dragging the dial, or a
   clock that is set, moves the hour by minutes at a step, so a lamp it passes changes at once,
   by less than a tenth of full light in any place.
4. **Tests that loop over every look**, and why this one should pass:
   - `looks_tests.rs`: unique name, blurb, has a look, label is the look's name; in the party list.
   - `project/dial_tests.rs`: default 0 in range, plain label; listed. `project/tests.rs`: 64.
   - `flashing.rs` tests: it has no rate of its own, so it runs up to speed 10.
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
- `no_place_ever_gives_a_tenth_of_full_light_so_none_can_flash`
- `nowhere_does_it_brighten_by_a_tenth_at_any_speed_or_to_any_music`
- `dragging_the_time_of_day_or_setting_the_clock_is_no_flash`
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

- Is the house bright enough? Its walls give a twentieth to a tenth of the projector's full light.
- On a wardrobe door at 3 m: are the figures at least 25 projector pixels tall, and do they read?
- Are the dim walls between the rooms (0.05) seen at all, or lost in the projector's black?
- Is the cat bright enough, and does the empty strip over the roof look right on a real door?

## Least sure of

- How it looks. Nobody has seen it, the furniture above all.
- "Every fourth beat" is kept only when lumap knows where the song is (Keep the beat, on as it
  comes). `AudioPulse` has no count of beats, so with music it only hears, the broom goes up every
  two seconds at speed 1, beside the beat.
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

## Second reading

Read 2026-12-22 by an agent that did not write it. Nothing was built and no Rust was run. The
numbers come from a throwaway Python copy of the drawing, kept out of the repository: a model of
the code, not the code.

**Verdict: ready for the proving lane.** No new logic: five constants and tests. Its lamps are
much dimmer than the writer drew them, and that is for a person to judge on the wall.

### What was wrong, and what was changed

- **Lamps switched at a step were flashes.** One place gave up to 0.31 of full light. Each room has
  two lit spells, so the dial taken up and back within a second made four rises, and a small wiggle
  across one hour made one at every pass. The look is a pure function and cannot ease a step.
  `who_lives_in_the_wardrobe.rs`: a wall is 0.22 to 0.34 (`WALL`, `NEAR_LAMP`; was 0.3 to 0.66), the lamp
  0.7 and a little smaller (`BULB`, `BULB_R`; was 0.85). Now the most any place gives is 0.093, over
  45 shapes from 1:4 to 4:1, every lamp on at once, and at a third of the size.
- **The arm in `flashing.rs` is gone**; the file is as it was. It was not needed even before: with
  the writer's lamps the broom, the bob and the man getting up moved a place by 0.053 at most.
  Without the arm the look also hears music in full at speeds over 2, and nothing warns at speed 6.
- **The silhouettes' edges over 180 beats a minute.** The bob still follows the beat. Its change of light
  is under a tenth by construction, even at one pixel: 0.076 at most in the copy (was 0.29).
- **Tests.** The new `no_place_ever_gives_a_tenth_of_full_light_so_none_can_flash` holds the bound itself.
  The two that counted rises allowed three and now allow none; they also take music that comes
  and goes from one picture to the next, a drag of twenty steps up and twenty back, and a clock told
  another hour twenty times a second. The white test went from 220 to 180, its share from over
  180 to over 100. The drag test would fail with the old lamps.

### The four checks

1. **FLASH: passes by construction.** No place can rise by a tenth because none holds a tenth. That
   covers every speed to 10, any `bass`, `env`, `beat_hit` and `beat_phase` on any picture, one beat a
   cycle, a song that starts, jumps or ends (`song_lock.rs` cuts to the new place or slides up to
   half a round in a beat: only people move), the hour told late after a start, and any drag. The
   one thing over a tenth is the lamp's own disc, at most 0.2 % of the picture. Nobody passes in front
   of it; a dragged dial does switch it at a step. In places a sixteenth across, one with a lamp in it
   gives up to 0.13, so only there, and only while a dial is dragged or a clock set, is there a rise.
   Movement alone stays under 0.05 there.
2. **WHITE: passes.** 179 of 255 at most, in the lamps; over 100 in 0.15 % of the picture.
3. **EASING: passes, with the writer's exception.** A lamp fades over half a second of the clock. A dial
   or a clock set by a person switches it at a step, small as above. Music that stops at once sits
   the man down at once. Sway 4 s, arm 8, broom 2, cat 16, its step 2 and tail 4 all divide the round
   of 16 s, and 32 beats are eight brooms, so `cycle` has no seam.
4. **LOOPS: passes by reading** `looks_tests`, `occasions_tests`, `dial_tests`, `project/tests`, `flashing`,
   `flash_tests`, `wall_tests`, `generator/mod.rs`, `helpers_tests`, `looks.rs`, `parity_all_content`. The
   first picture at 03:00 has 30 % of its pixels over 4 of 255 with the look's own tint. At 32 by 32
   the picture still changes between 1.25 and 2.3 s.

### Read as a compiler

- The closures in `limb`, `block` and `wash` borrow only `lit` (edition 2021) and call `around` on a copy
  of the canvas: allowed. `hours` returns arrays of different lengths where a slice is expected: each
  arm is coerced. `&mut lit` in the `Pen` literal is coerced from the `Vec`.
- `hour_for`, `hash`, `scratch` and the canvas helpers are all visible from `library/`.
- Counts and lists agree: 60 looks, 64 kinds, the dials in the order of `ALL`, the party list.
- `render_told`: the `_` arm is the line that was there. Another look that reads the hour adds an arm
  before it; keep both when they merge. The same goes for the counts and the three lists.

**A build is most likely to reject:** a pedantic lint in the tests, then the UI test's click on the
tile if the Library draws it out of sight.

### "Lines the lane must add"

Still right: the name, the blurb and the dial's label have not changed.
The glossary's entry in the form of its neighbour, Window light:

    {"name": "Who lives in the wardrobe", "also": [], "how": "N", "goes_to": "design/library.md#light-and-set-up", "group": "Looks", "says": "A look that cuts away the front of a wardrobe or a door and shows small people living inside, on your time."},

### Risks left

- How it looks, above all whether it is bright enough. A brighter house brings the dial's flash back:
  it would need the dial eased in `generator/mod.rs`, which can remember, before the lamps go up.
- The bound is on what the look draws. A projector's own brightness curve is not known here.
- With one beat a cycle asked for, everybody hurries sixteen times and more. Safe, and silly.
- The cost is not measured.
