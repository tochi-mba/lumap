# First dance

Written 2026-12-22, not built or run. The look is drawn, registered, and has its dial.

## Files changed

- `crates/lumap-sources/src/generator/library/first_dance.rs` (new): the look.
- `crates/lumap-sources/src/generator/library/first_dance_tests.rs` (new): its tests.
- `crates/lumap-sources/src/generator/library/mod.rs`: the `mod` line, an arm in `render`, and `render_dialled` as a `match`.
- `crates/lumap-core/src/project/source_types.rs`: `GeneratorKind::FirstDance` (`first_dance` in a file).
- `crates/lumap-core/src/project/generators.rs`: `ALL` (63 to 64), category (Romance), label, dial, `cycle`, `has_beginning`, `dial_sets_its_length`.
- `crates/lumap-core/src/looks.rs`: the look, last of the Romance looks.
- `crates/lumap-core/src/looks_tests.rs`: the count (59 to 60) and the list of looks that move with the music.
- `crates/lumap-core/src/project/tests.rs`: the pinned length of `ALL` (63 to 64).
- `crates/lumap-core/src/project/dial_tests.rs`: the list of looks with a dial, and one new test.
- `crates/lumap-app/src/editor/ui_tests/content_tests.rs`: "Romance (2)" is now "Romance (3)".
- `crates/lumap-app/src/editor/ui_tests/looks_tests.rs`: one new test.

No `SCHEMA_VERSION` bump: the kind is one more word a file may use, no older file has it, and
nothing in an older file is read differently.

### How it goes

- 24 beats (16 s) of walking: gold from one end, silver from the other, winding in to the middle.
  24 is whole bars in threes and in fours, so every dance begins on a one.
- Then the dance: a box step in three, a slow rock in four, or a cha-cha in four, the couple
  turning once in 48 beats and going round the surface in 96. Every 180 beats, from about a minute
  and a half in, twenty paw prints run straight through, one way and then the other.
- At most 18 prints are lit at once by counting (12 of feet, 6 of paws).

### The four things about people

1. **No place ever gives a tenth of full light**, so nothing it does is a flash, at any speed, on
   any song, with any dial (changed at the second reading, see the end). It has no arm in
   `flashing.rs` and is not held at any speed.
2. **Nothing is white.** The brightest part of any ink is 0.44 (gold's red); most of the picture is true black.
3. **It is eased.** Prints glow up over a third of a beat and fade over four. The first picture is at
   70 % of the light, not black, because tiles and `parity_all_content.rs` look at the first moment.
   There is no loop to come round: every movement is a sine of the beat.
   **Moving the dial** puts every foot somewhere else, so the kind is in `dial_sets_its_length`: it
   goes back to its dim beginning and waits there until the dial is still. See "Least sure of" for a song.
4. **The tests that go over every look**, read one by one:
   - `looks_tests.rs`: unique ASCII name, label equal to the name, count and music list updated. Its
     `beats_per_cycle` is `cycle`'s beats (1) because it moves with the music.
   - `project/tests.rs`: the length of `ALL`; unique labels; the Seasonal list is untouched.
   - `project/dial_tests.rs`: in the list, in `ALL`'s order; default 0 is the waltz.
   - `project/flashing.rs`: no rate, so no hold and no warning; `fewest_beats_per_cycle` is 0.
   - `generator/mod.rs`: 1.25 s and 2.3 s are different steps; tint and alpha come from `Canvas::paint`;
     any shape; a quiet pulse has a pump of exactly 1, so silence is the plain picture.
   - `flash_tests.rs`: point 1. `wall_tests.rs`: 12 s and 20 s are ordinary beats; it is square until told.
   - `helpers_tests.rs`: dial unset, and at its default, are the same call.
   - `generator/looks.rs`: counts `library/` already.
   - `parity_all_content.rs`: lit at its first moment.
   - the app's `content_tests.rs` pins the number of Romance looks: changed, see above.

### Claims in the to-do that are not so

- "Tint of the first pair (default gold)": a look's tint colours all of it
  (`every_generator_is_deterministic_and_consistent` refuses red anywhere under a green tint), so
  gold and silver are drawn in and the tint is white as it comes.
- "With music each step lands on a beat": only with a song whose beats are known (the show maker
  listened to it) and "Keep the song's beat" on, which it is as the look comes. For any other sound a
  look is told how far through a beat it is, never which beat: the steps keep their own 90 a minute and only swell on it.
- "`BEAT_GAP_LEAST` for how often steps can come": not used. The count, and every other beat over
  180 a minute, come from `beats_a_cycle` in `crates/lumap-sources/src/song_lock.rs`.
- "A true box step turning slowly" is six beats, two bars of three.
- "The size of a real shoe on a floor": a look is not told centimetres. A shoe is 0.11 of the short
  side (about a ninth, not a twelfth), a real one on a floor about 2.5 m across; it reads better at 96 pixels.

## Tests written

`cargo nextest run -p lumap-sources generator::library::first_dance`:

- `left_and_right_take_turns_from_the_first_step_to_the_last`
- `a_waltz_is_in_three_the_others_in_four_and_only_the_cha_cha_steps_between_beats`
- `no_print_leaves_the_surface_and_there_are_never_more_than_24`
- `they_start_at_the_two_ends_and_dance_face_to_face_in_the_middle`
- `small_paws_run_straight_through_now_and_then_one_way_and_then_the_other`
- `it_is_dark_with_a_few_coloured_prints_and_never_near_white`
- `the_same_moment_is_the_same_picture_and_a_beat_only_swells_it`
- `it_shows_four_dim_prints_from_the_very_first_moment`
- `on_a_song_each_step_is_on_a_beat_and_on_every_other_of_a_very_fast_one`
- `start_again_goes_back_to_the_two_of_them_waiting`
- `every_ink_on_top_of_the_others_is_under_a_tenth_of_full_light`
- `no_place_gives_a_tenth_of_full_light_at_any_speed_whatever_the_music_does`
- `dragging_the_dance_from_end_to_end_while_it_runs_does_not_flash`
- `the_dial_chooses_the_dance`

`cargo nextest run -p lumap-core the_first_dance_is_a_waltz_until_another_is_chosen`

`cargo nextest run -p lumap-app the_first_dance_goes_on_the_chosen_surface_with_its_dances_and_start_again filters_narrow_the_library`

And the ones that go over every look: `cargo nextest run -p lumap-core`,
`cargo nextest run -p lumap-sources generator::`, `cargo nextest run -p lumap-render --test parity_all_content`.

## To check by hand in the app

- The tile at 96 pixels: a few gold and a few silver prints that look like shoes, and the music badge.
  The first picture has six: the two pairs waiting, and each dancer's first step.
- On a square, a door, a shelf and a wide wall: the walk, the meeting (16 s), each dance, and the paws
  (96 s in at speed 1).
- With a song the show maker listened to, a waltz above all: a step on each beat and the count starting on a one.
- Whether the dial's label fits its panel: it is long.
- What a frame costs in a release build at 960 by 540: not measured.

## To check on the real rig

- **The prints are dim on purpose: at their brightest under a tenth of full light** (gold 0.082, silver
  0.068). At a fast speed a foot comes down in one place many times a second, and a rise of less than a
  tenth is not a flash. Can they be seen in the light the room will have? If not, do not brighten the
  inks: the to-do `looks-are-told-an-eased-dial-and-hour` is what could let them be brighter later.
- Over another picture (it comes with "Brighten (add)"): is it calm at speed 1, and at a fast speed? See
  "Third reading".
- On a floor: are the prints about a shoe long, and can two people stand on them and dance it?
- On a door: is it as funny as hoped, and do the paws read as paws?

## Lines the lane must add

- Glossary (`docs/terms.json`): "First dance": "A look: a gold and a silver pair of glowing
  footprints walk up to each other and dance, a waltz, a slow dance or a cha-cha."
- Dial label: "Dance: 1 waltz in three, 2 slow dance in four, 3 cha-cha".
- `docs/design/looks.md`: Romance (3). `docs/design/media.md`: 64 patterns, and "first dance" after "candlelight".
- What's new and CHANGELOG: "New look: First dance".

## Line for the looks page

**First dance**: two pairs of glowing footprints, gold and silver, find each other and dance, on a
floor or straight up a door.

## Least sure of

- **On a song, Start again and the dial do not go back to the beginning.** `GeneratorSource::frame`
  puts the phase to 0, and then `SongLock::phase` puts it where the song is. So with a song the
  walk is seen when the song starts, a look put up mid-song is already dancing, and moving the dial
  changes the dance on the spot, which is a cut of small dim prints and no flash. The cure is in
  `generator/mod.rs`: `todo/start-again-on-a-song.md`. Tetris has the same gap for Start again.
- A song that begins again, or a look that catches a song's beat after running without one, cuts to
  where the song is, as every look held on a song does.
- `static DANCES` holds `&'static` slices of tuples of `f64`; I believe that needs nothing more.
- Closures handed to `stamp` borrow `c` while `dots` is borrowed mutably: two different variables.
- The tests that watch every pixel draw 1,080 pictures of 64 by 64; not timed in a debug build.

## Left on the to-do

- The hint under the dial ("Pick three for a waltz, four for most songs. lumap does not guess."): no
  look's dial has a hint, so `look_dial` in `source_settings.rs` would need a place for one.
- Named choices in place of the numbers 1, 2, 3 on the dial, for the same reason.
- A shoe's real size on a floor whose size is known.
- The cost in a release build, renders looked at, the docs, the glossary and the changelog.

## Second reading

Read 2026-12-22 by an agent who did not write it. Nothing was built or run; the look's sums were
tried in a new throwaway Python copy, kept out of the repository.

**Changed:**

- `first_dance.rs`: the inks are darker. Where prints cross, each part of a pixel is the brightest of
  the prints there, so what matters is the brightest red, green and blue of gold, silver and copper
  taken together: 0.093 of full light at the most (gold alone 0.082, silver 0.068). Before, gold
  alone gave 0.42.
- `flashing.rs` and `project/mod.rs` are back as they were: no arm, no "would flash 6.0 times a
  second", no speed limit, no new public constant. The 1.5 beats a second live in the look, and
  `on_a_song_each_step_is_on_a_beat_and_on_every_other_of_a_very_fast_one` ties them to `cycle`.
- The start is at 70 % of the light, not 35 %: with darker inks, 35 % left about 19 pixels where
  `parity_all_content.rs` wants more than 20. By the copy it is now about 32.
- `first_dance_tests.rs`: the two tests that counted rises (at most 3 allowed) now ask that no pixel
  of any picture reaches a tenth of full light. That leaves no rise to count and is stricter. The
  first runs at speed 10, then back at -10, with a pulse whose every part jumps between pictures.
  A new test asks it of the inks themselves. Brightness bounds follow the new inks, and the ceiling
  went from 240 to 120. The paws' colour is told from gold by its ratio of red to green, and is
  checked to be absent before they run. 1,080 pictures in place of 2,250.
- New to-do: `start-again-on-a-song`.

**The four checks:**

1. FLASH: a flash needs a rise of a tenth of full light. Every pixel is an ink times numbers that are
   never over 1 (`glow`, `gain`, `cover`, the halo, the vignette, the tint), and `pump` is never over 1
   whatever the pulse. So no rise can reach a tenth: not at speed 10 (where a foot does come down in
   one place about seven times a second), not on a beat, not on a cut. The limiter is not needed.
2. WHITE: no part of any pixel is over 113 of 255; over 87 % of each picture tried is black.
3. EASING: prints come up over a third of a beat and fade over four. Every movement is a sine of the
   beat, so there is no seam; 12 s and 20 s, which `wall_tests.rs` asks about, are landings, where the
   print is at its smooth top. Start again, a scrub and a dial moved on a song are cuts, all under a tenth.
4. LOOPS: every test over `ALL` or `LOOKS` was read against it. The pinned counts agree: 64 kinds,
   60 looks, 3 in Romance, the dial list, the list of looks that move with the music.

**The dial stays in `dial_sets_its_length`.** Without a song a new dance starts from the walk, so it is
16 s at speed 1 before the new dance is seen. On a song it changes on the spot. Both are safe.

**Risks left:**

- The look is much dimmer than it was written: about half the pixel value. Whether it still glows in a
  lit room, and whether silver reads as silver and not blue, is for the rig. Do not brighten the inks
  to cure it: that needs prints that land slowly in real seconds, or the arm back.
- A show file edited by hand to a negative speed shows the two pairs waiting (six prints) and never
  moving, since the time never passes 0: harmless. The app and OSC cannot set one.
- `looks_tests.rs` in lumap-core now counts 60 while README, the manual and the site say fifty-nine:
  `check-docs` fails until the lane changes them.
- A build is most likely to reject: the lifetimes of the `copper` closure given to `filter` in the paws test.

**Verdict:** needs a third reader before the proving lane, because the inks and the safety argument are
new and were written by the second reader.

## Third reading

Read 2026-12-22 by an agent who wrote none of it. Nothing was built or run; the sums below come from a
new throwaway Python copy made from the Rust, kept out of the repository.

**The safety argument, checked line by line through `draw`.** For the look's own picture it holds:

- No additive path. The layer starts black (`scratch::take` clears it); `stamp` is its only writer and
  takes `max` part by part. The halo is `sole(..).max(halo)`, inside the same product, not added.
- Every factor is at most 1: `glow` (two smooth steps), `gain` (0.7 + 0.3 times a smooth step), `pump`
  (clamps its own parts, 0.7 to 1), `cover`, the halo (at most 0.14), the vignette. `Ink::of` clamps the
  tint to 0..1 before use, and the pixel is clamped again.
- The three inks together are 0.0895 of full light; rounded up with the dither's step, 0.0927.
- `light` in the tests is the function in `flash_tests.rs`, asked of each pixel, which is stricter than
  the mean of a place asked there. An ink of 0.12 fails the ink test and, since a print's middle is
  covered whole even at 64 by 64, both picture tests.

**Where it does not hold, which the second reading did not say.** The bound is on the look's picture, not
on the wall. The look comes with "Brighten (add)", and adding is done on encoded values, so over a lit
picture the same print is a bigger step of light: 0.23 over a grey of 64 and 0.41 over a grey of 128, by
the copy. An output's brightness or gain over 1 lifts it too. At speed 10 single pixels then rise up to
six times a second. What still holds is the size: at most 13 % of the picture is lit, and lumap's rule
counts a flash when a quarter does it. Measured as `flash_tests.rs` does (64 by 64, speeds 1, 2.5 and 10,
three dances, over 0, 64 and 128), no place passed one flash a second and the quarter had none. So the look
is inside the rule both ways, but "no pixel can ever change by a tenth" is true only over black.

**Changed:**

- `first_dance.rs`: the opening comment says the above. No drawing changed, nothing is brighter.
- `first_dance_tests.rs`: the speed 10 test also asks that under a fifth of every picture is lit (by the
  copy 13 % at most); the first picture is asked for all six of its prints.
- This file: the rig list says the prints are dim and why, and the first picture has six prints, not four.

**The count in `parity_all_content`.** It counts pixels of a 64 by 36 render with red, green or blue over
4, on a surface 84 % of it each way, and wants more than 20. From the Rust, with the look drawn 341 by 192
and sampled as the reference renderer does: 37 at the first moment, 35 after 0.2 s. (The second reading's
32 was low.) A shoe of 0.13 in place of 0.11 gives only 39, so the prints were left as they are.

**Read and found right:** the dial's restart and wait in `GeneratorSource`, and on a song the change on the
spot; the 30 steps of the drag test, through `FrameSource::configure`; the `copper` closure (its
parameter's type is written out, it holds nothing and so is `Copy`); the casts, which the workspace allows;
1.5 beats a second, private to the look, used, and tied to `cycle` by a test; `flashing.rs` and
`project/mod.rs` the same as the base; 64 kinds, 60 looks, Romance (3), the dial list, the music list.

**Verdict:** ready for the proving lane.
