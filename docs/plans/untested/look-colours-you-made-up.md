# Colours you made up

Written, not built or run. A picture in strong, wrong colours at one brightness with a dot to
stare at; after 20 seconds it turns to greys, which tired eyes fill with the true colours. Four
pictures: balloons, poppies, beach huts, fruit.

Its sums and shapes were copied by hand into a throwaway Python script and looked at, at 256x192,
341x192 and 120x240. There the coloured picture was even to 0.002 of full light, 93 % or more of
it strongly coloured, and the brightest grey 198 of 255. That says nothing about the Rust. The
dot, the words and the timing were not in that script.

## Files changed

- `crates/lumap-sources/src/generator/library/colours_you_made_up.rs` (new): the look.
- `crates/lumap-sources/src/generator/library/colours_you_made_up_tests.rs` (new): its tests.
- `crates/lumap-sources/src/generator/library/mod.rs`: the `mod` line, the arm in `render`, and the
  first arm in `render_dialled`, in place of its placeholder body.
- `crates/lumap-core/src/project/source_types.rs`: `GeneratorKind::ColoursYouMadeUp`
  (`colours_you_made_up` in a file). No `SCHEMA_VERSION` bump: the enum is written by name, and no
  old file has the new name. An older lumap cannot read a show that uses it, as with every new look.
- `crates/lumap-core/src/project/generators.rs`: `ALL` (63 to 64), category (Illusions), label,
  `dial`, `has_beginning`. `crates/lumap-core/src/project/dial_tests.rs`: the kind in the list of
  looks with a dial.
- `crates/lumap-core/src/looks.rs`: its `Look`, last of the illusions.
- `crates/lumap-core/src/looks_tests.rs`: 59 to 60. `crates/lumap-core/src/project/tests.rs`: 63 to 64.
- `crates/lumap-app/src/editor/ui_tests/looks_tests.rs`: one new test.

The docs' count of optical illusions (7, `docs/design/looks.md`) becomes 8, and the counts of
looks and of patterns go up by one; `cargo xtask check-docs` counts all three.

## Tests written

In `colours_you_made_up_tests.rs`, run by
`cargo nextest run -p lumap-sources generator::library::colours_you_made_up`:

- `the_grey_picture_has_no_colour_at_all`: red, green and blue equal at every pixel of all four, no
  part over 204.
- `the_stared_at_picture_is_strongly_coloured_and_equally_bright_all_over`
- `a_red_poppy_is_stared_at_as_blue_green_and_a_blue_sky_as_orange`
- `a_round_is_one_change_to_grey_between_fades`
- `a_longer_staring_time_puts_the_change_off_and_nothing_else`
- `it_comes_round_with_no_jump`
- `nothing_is_near_white_and_nowhere_brightens_more_than_three_times_a_second`: all four pictures at
  speed 10 with the shortest staring time, no part of any pixel at 230 or more.
- `the_music_changes_nothing_and_the_same_moment_is_the_same_picture`
- `it_draws_at_any_shape_and_writes_only_where_it_can_be_read`
- `it_shows_something_from_the_very_first_moment`
- `start_again_starts_the_staring_again`

In the app: `cargo nextest run -p lumap-app colours_you_made_up_goes_on_a_surface_and_can_be_started_again`.

### The four people-safety checks

1. **Never brighter more than three times a second.** The shortest round (12 s of staring) is 30.5 s
   at speed 1, so 3.05 s at speed 10, the fastest there is. In it the dot and words come up, the
   picture comes up, and it turns to grey: at most three rises in three seconds. The coloured
   picture is even at a quarter of full light and the greys average 0.16 to 0.24, so the change is
   a small step in light. The music is ignored.
2. **Never white.** Greys stop at 78 %, colours at 85 %, the dot and the words at 80 % of the range.
3. **Eased.** Picture, dot and words fade in and out. The change to grey is a quarter of a second,
   not a cut (see "Least sure of").
4. **Existing tests over every look or kind**, by reading:
   - `flash_tests.rs`: one rise and small steps in the 30 s of the look it sees.
   - `wall_tests.rs`, `no_look_jumps_where_its_loop_comes_round`: it looks at 12 s and 20 s, when
     this look holds still (the change is at 22 s). **No exception is needed.** The native-size test
     passes: 256x256.
   - `generator/mod.rs`: the tests that need 1.25 s and 2.3 s to differ pass because the picture is
     still fading in at 1.25 s. Tint, alpha, shape, quiet and cost pass; the painted picture is kept.
   - `helpers_tests.rs`: the dial at its default is 20 s to the last bit (it counts whole seconds),
     so it draws what no dial draws.
   - `parity_all_content.rs` draws at 0 s, before the picture is there. The dot has a soft light
     round it then, about 60 lit pixels at the size it uses, where over 20 are needed.
   - lumap-core `looks_tests.rs`, `project/tests.rs`, `dial_tests.rs`, `flashing.rs`: pass with the
     counts and the dial list changed; it has no flash rate and no cycle.
   - `ui_tests/looks_tests.rs`: no loop over looks there; one test added.
   - `generator/looks.rs` and `generator/illusions.rs`: both count the looks in `library/`, and this
     one is bright enough at 1.25 s for the second.

## To check by hand in the app

- The tile is called "Colours you made up" and reads at its small size. For about a quarter of the
  time it is dark, with only the dot coming back at the end: decide whether that is right in a list.
- On a surface: the dot and "Look at the dot" first, then the picture; the words go after 14 s.
- "Staring time (12 to 30 s)" moves the change to grey. Start again brings back the first
  picture. Undo takes the look off.
- Door, shelf and square shapes through `lumap render`: the words are whole on each.
- `generator_costs`, and 600 frames at 960x540 in a release build. The first frame of each picture
  is the dear one; after the first picture it falls in the dark rest.

## To check on the real rig

- On a plain pale wall, three people who have not seen it stare for 20 s: what colour are the
  poppies? If it is weak, try `STRENGTH`, `EVEN` and `GREY_LIGHT` at the top of the file.
- The words can be read from the sofa.
- The dark rest is long enough for the last picture's ghost to go.

## Least sure of

- **The change takes 0.25 s; the to-do asks for one cut.** The crew's rule is that nothing is cut.
  To the eye it should be the same, but nobody has looked. `TURN` is the number.
- The words fade after 14 s, where the to-do keeps them up: read late, they pull the eye off the dot,
  and left up they would leave a ghost of their own in the grey. Someone who walks in late has only
  the dot.
- A tint that is not a grey tints the grey picture too, because every look must honour its tint
  (`every_generator_is_deterministic_and_consistent`). "Colour strength through the tint" cannot
  be had that way.
- The speed also changes the staring time: at 2 it is 10 s.
- The words are written with `status::canvas` and the banner's font, and their coverage is read back
  from the alpha, which holds while the ink is under that canvas's knee of 0.75 (`WRITTEN`).
- `mod library` and its `canvas` imports are private to `generator`; a compiler may still have a
  word about visibility, or clippy about the unused `_pulse` parameter.
- `balloon_half` jumps by a hair where the round top meets the straight side.
- Painting holds the lock on the kept pictures, so two surfaces of different shapes wait for each
  other the first time.
- The UI test finds the tile, "Redo" and "Start again" by label, and assumes each is there once.

## Line for the looks page

**Colours you made up**: Stare at the dot for twenty seconds, and a grey picture turns to full colour
that is not there; for a plain pale wall.

## Left on the to-do

- `Move with the music` is still offered and does nothing. Greying it with "This look keeps its own
  time" needs a way for a kind to say so, and `music_toggle` in `panels/source_settings.rs` to ask.
  Several looks will want the same: one change for all of them.
- A colour strength of its own, if the wall shows one is wanted.
- The counts and the line in the guides, the changelog, and three people in front of a wall.
