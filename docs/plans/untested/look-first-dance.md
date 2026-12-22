# First dance

Written 2026-12-22, not built or run. The look is drawn, registered, and has its dial.

## Files changed

- `crates/lumap-sources/src/generator/library/first_dance.rs` (new): the look.
- `crates/lumap-sources/src/generator/library/first_dance_tests.rs` (new): its tests.
- `crates/lumap-sources/src/generator/library/mod.rs`: the `mod` line, an arm in `render`, and `render_dialled` as a `match`.
- `crates/lumap-core/src/project/source_types.rs`: `GeneratorKind::FirstDance` (`first_dance` in a file).
- `crates/lumap-core/src/project/generators.rs`: `ALL` (63 to 64), category (Romance), label, dial, `cycle`, `has_beginning`, `dial_sets_its_length`.
- `crates/lumap-core/src/project/flashing.rs` and `project/mod.rs`: `FIRST_DANCE_BEATS_PER_SECOND` (1.5), its arm in `flashes_per_second`, one line in a test's table.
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

1. **No place lights up more than three times a second.** A foot comes down once a beat (in the
   cha-cha twice in some beats, but on different feet in different places), and a foot is back in the
   same place at the soonest two beats later. There are 1.5 beats a second at speed 1.
   `flashing.rs` has an arm for it, so it is drawn at speed 2 at most: three beats a second. It
   needs that arm because the prints are the steps: at speed 10 a foot would come down in the same
   place more than seven times a second, and no way of drawing a step on the beat avoids it. (By the measure of
   `flash_tests.rs`, a quarter of the picture, it would hardly count.) On a song, `beats_a_cycle`
   keeps it to three beats a second. The music's own swell is the shared `pump`, softened to under a
   tenth because the kind's rate is over one a second. Prints on top of each other take the brighter, never the sum.
2. **Nothing is white.** The brightest part of any ink is 0.92 (gold's red); most of the picture is true black.
3. **It is eased.** Prints glow up over a third of a beat and fade over four. The first picture is at
   35 % of the light, not black, because tiles and `parity_all_content.rs` look at the first moment.
   There is no loop to come round: every movement is a sine of the beat.
   **Moving the dial** puts every foot somewhere else, so the kind is in `dial_sets_its_length`: it
   goes back to its dim beginning and waits there until the dial is still. See "Least sure of" for a song.
4. **The tests that go over every look**, read one by one:
   - `looks_tests.rs`: unique ASCII name, label equal to the name, count and music list updated. Its
     `beats_per_cycle` is `cycle`'s beats (1) because it moves with the music.
   - `project/tests.rs`: the length of `ALL`; unique labels; the Seasonal list is untouched.
   - `project/dial_tests.rs`: in the list, in `ALL`'s order; default 0 is the waltz.
   - `project/flashing.rs`: held at speed 2, over the 1.2 the test asks; `fewest_beats_per_cycle` is 0.
   - `generator/mod.rs`: 1.25 s and 2.3 s are different steps; tint and alpha come from `Canvas::paint`;
     any shape; a quiet pulse has a pump of exactly 1, so silence is the plain picture.
   - `flash_tests.rs`: point 1. `wall_tests.rs`: 12 s and 20 s are ordinary beats; it is square until told.
   - `helpers_tests.rs`: dial unset, and at its default, are the same call.
   - `generator/looks.rs`: counts `library/` already.
   - `parity_all_content.rs`: lit at its first moment.
   - the app's `content_tests.rs` pins the number of Romance looks: changed, see above.

The drawing's sums were tried in a throwaway Python copy (not in the repository): per pixel, at
three beats a second, at most 2 rises a second in each dance; at most 3 while the dial is dragged
from end to end in a second on a song; 35 pixels over 4 of 255 in red at the first moment on 54 by 30; no print within
0.08 of an edge. That checks the sums, not this code.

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
- `no_place_lights_up_more_than_three_times_a_second_at_any_speed_music_and_all`
- `dragging_the_dance_from_end_to_end_while_it_runs_does_not_flash`
- `the_dial_chooses_the_dance`

`cargo nextest run -p lumap-core the_first_dance_is_a_waltz_until_another_is_chosen`

`cargo nextest run -p lumap-app the_first_dance_goes_on_the_chosen_surface_with_its_dances_and_start_again filters_narrow_the_library`

And the ones that go over every look: `cargo nextest run -p lumap-core`,
`cargo nextest run -p lumap-sources generator::`, `cargo nextest run -p lumap-render --test parity_all_content`.

## To check by hand in the app

- The tile at 96 pixels: four prints, two gold and two silver, that look like shoes, and the music badge.
- On a square, a door, a shelf and a wide wall: the walk, the meeting (16 s), each dance, and the paws
  (96 s in at speed 1).
- With a song the show maker listened to, a waltz above all: a step on each beat and the count starting on a one.
- Whether the dial's label fits its panel: it is long.
- What a frame costs in a release build at 960 by 540: not measured.

## To check on the real rig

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
  changes the dance on the spot, which is a cut of small prints. By the Python copy a one-second
  drag stays at 3 rises, right at the limit, and the test here asks the same of the code; somebody
  shaking the dial quicker than that is not covered. The cure is in `generator/mod.rs`, another crew's
  file. Tetris has the same gap for Start again.
- A song that begins again, or a look that catches a song's beat after running without one, cuts to
  where the song is, as every look held on a song does.
- Its warning over speed 2 says it "would flash 6.0 times a second", which is a hard word for footprints.
- `static DANCES` holds `&'static` slices of tuples of `f64`; I believe that needs nothing more.
- Closures handed to `stamp` borrow `c` while `dots` is borrowed mutably: two different variables.
- The tests that watch every pixel draw some 2,250 pictures of 64 by 64; not timed in a debug build.

## Left on the to-do

- The hint under the dial ("Pick three for a waltz, four for most songs. lumap does not guess."): no
  look's dial has a hint, so `look_dial` in `source_settings.rs` would need a place for one.
- Named choices in place of the numbers 1, 2, 3 on the dial, for the same reason.
- A shoe's real size on a floor whose size is known.
- Start again and the dial on a song (see "Least sure of").
- The cost in a release build, renders looked at, the docs, the glossary and the changelog.
