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

## Second reading

Read against the source on 2026-12-22 by someone who did not write it. No cargo was run.

**Verdict: not ready. Moving the staring time while the look runs flashes the whole wall.**

`moment` works out where in a round it is from `t` divided by the round's length, and the dial sets
that length. After the first round, each second the dial moves throws the picture to an unrelated
moment: dark, coloured or grey, in one cut. Copied into a throwaway Python script, a one-second
drag of the slider from 12 to 30 made one place brighten by a tenth of full light or more 7 times
at 10 minutes in, 5 at 30 minutes, 6 at an hour and 6 at two hours. The limit is three. The slider
is live while it is dragged, and `/source/<id>/dial` from a fader or over OSC does the same. No
test sees it: every one keeps the dial still. It also breaks the "never a cut" rule.

What would settle it, for whoever holds the file or the design (not done here):

- **Start the round again when the dial moves.** `GeneratorSource::configure` in
  `crates/lumap-sources/src/generator/mod.rs` (another crew's file) already has the hook for Start
  again. For this kind, the line that sets it becomes
  `self.start_again |= *restart_token != self.restart_token || (*pattern == GeneratorKind::ColoursYouMadeUp && *dial != self.dial);`
  A drag then goes dark once and stays at the dot until it stops. The ten-second rest stays.
- Or give every round the same length, the rest taking what the staring does not. That stays in
  the look's own file, but at the default the rest is 20 s, not the ten the to-do asks for, and a
  dial moved to and fro can still flash.

Either way it needs a test that runs a `GeneratorSource` for some minutes, moves the dial from end
to end in a second through `FrameSource::configure`, and counts the rises.

### The four checks

1. **Flash: fails, by the dial (above).** With the dial still it holds at every speed. The app
   clamps speed to 10 (`params.rs`, and `safe_speed` for a file); the shortest round is then 3.05 s
   and a place brightens at most three times in it, never twice within a second.
   The change to grey **is** a rise in some places. The coloured picture is even at 0.25 of full
   light, but the grey keeps the picture's own light, 0 to 0.57, so pale places go up by as much as
   0.3 and dark ones down. "A small step in light" above holds for the average only. It counts as one
   of the three. Part way through the turn a strong colour dips by about 0.02 at most, so no extra
   rise.
2. **White: holds.** Most is 0.7 of full light in one colour (218 of 255), the grey of white is 199,
   dot and words 204. Asserted under 230 over all four pictures, and 204 for the grey.
3. **Easing: fails, by the dial (above).** Otherwise every part eases, the turn takes 0.25 s and the
   loop comes round on the same dot and words. The dot and words are there at once when the look is
   first put on, and Start again cuts to them, as Tetris does.
4. **Loops: holds, by reading.** `flash_tests`, `wall_tests`, the `ALL` loops in `generator/mod.rs`,
   `helpers_tests`, `illusions.rs`, `looks.rs`, `parity_all_content.rs`, and in lumap-core
   `looks_tests`, `dial_tests`, `tests` and `flashing`.

### Also checked

- The dial: `render` passes `None`, which is `8/18`, which rounds to 20 s, so it and
  `render_dialled` agree. The match is `Some(match kind { .., _ => return None })`, so another look
  adds one line. No other `match` over `GeneratorKind` needs an arm.
- Start again puts the look's clock at 0: the dot and the words, before the first picture.
- The lock on the kept pictures is held while one is painted, as `helpers::TimedLayer` does. It
  survives a panic, and nothing under it waits for the drawing threads. The kinetic column and the
  stars keep only per-thread buffers. More than six sizes and pictures in use at once would paint on
  every frame.
- The words: `status::canvas`, the embedded Inter SemiBold through `banner::layout::font`, both
  visible from here. Plain ASCII.
- The UI test: "Redo" is clicked the same way in `core_tests.rs`, and "Start again" is a label only
  in `source_settings.rs` (the arcade's is hover text).

### Fixed

- `colours_you_made_up_tests.rs`, the flash and white test: drawn at 120 pixels, not 24, so it has
  the words and the shade that lifts when they go. At 24 it never saw either.
- `looks_tests.rs`: after Redo, assert that the look is back on the surface, as the comment says.

### What a build is most likely to reject

Nothing found that should not compile. The likeliest trouble is a threshold in the look's own tests
(over 40 greys, half the picture strongly coloured), and the time the flash test now takes: 366
pictures of 120 by 120. `crew5/base` has since changed `library/mod.rs` too; git merges the two cleanly.

## Third reading

Read and changed on 2026-12-22 by a third reader. No cargo was run; the numbers below are from a
throwaway Python copy of the sums, not from the Rust.

**Verdict: ready for the proving lane.** The reason for "not ready" above is answered in the code
and has a test; neither has been built or run.

### What changed

- `crates/lumap-core/src/project/generators.rs`, `dial_sets_its_length`: true for this look.
  `GeneratorSource::configure` then starts the look again whenever its dial moves (from the base).
- `crates/lumap-sources/src/generator/mod.rs`: `DIAL_SETTLES` (half a second) and the field
  `dial_moved`. Such a look also **waits at its beginning until the dial has been still that long**.
  Starting again alone was not enough: at speed 10 the picture comes up in a fifth of a second, so a
  slow drag, five steps a second, let it up between steps and cut it away at each: 5 rises a second.
  This serves every look that `dial_sets_its_length` names, so it belongs in the shared base.
- `colours_you_made_up_tests.rs`: `dragging_the_staring_time_while_it_runs_does_not_flash`, and the
  count of rises taken out of the older flash test into `rises` and `most_in_a_second` for both.

### Why a drag is safe now

- The beginning is the dot and the words in full and no picture. The first step of a drag cuts to it
  once; until half a second after the last step every frame is that same picture, whatever the
  dial says. Then the picture fades in: one rise.
- The dot and words are **not** eased in from nothing, on purpose. They are what holds still
  through a drag, and the look must show something at its first moment (its own test, and
  `parity_all_content.rs`).
- In the sums, at speeds 1, 3, 5 and 10, from 5 minutes to an hour in, with steps from every frame
  to every 0.73 s: at most 2 rises a second. Before: up to 8.
- The test drags end to end in one second at speed 1, ten minutes and an hour in, and slowly at
  speed 10. It also draws the quick drag without starting again and asserts more than three, so the
  count is shown to see the flash (7 and 5 in the sums). With `dial_sets_its_length` false it fails
  at its first moved frame; without the wait the slow drag fails.

### What a build may reject, and what is left

- Nothing found that should not compile, in these lines or in the second reader's. The new test draws about
  700 pictures of 120 by 120, which may be slow in a debug build.
- The first step of a drag is still one cut, to the dot, as Start again is.
- Start again itself has no such wait: pressed or sent over OSC four or more times a second at speed
  10 it could still flash, and Tetris shares that path.
- A fader that trembles by less than a second of staring still starts the look again each time: it
  stays at the dot, dark and safe, until the fader is still.
- `/source/<id>/dial` faded by a cue holds the look at the dot until the fade is over.

## Proving

2026-12-22, by the proving lane, with six other looks on `crew5/integration-1`. It compiled and passed
clippy as it came; nothing in the look was changed.

```
$ cargo nextest run -p lumap-sources generator::library::colours_you_made_up
Summary [   0.822s] 12 tests run: 12 passed, 1127 skipped
$ cargo nextest run -p lumap-app colours_you_made_up_goes
Summary [   1.097s] 1 test run: 1 passed, 1320 skipped
$ cargo nextest run -p lumap-core
Summary [   2.078s] 1014 tests run: 1014 passed, 0 skipped
$ cargo nextest run --no-fail-fast -p lumap-sources
Summary [  34.960s] 1133 tests run: 1132 passed, 1 failed, 6 skipped
$ LUMAP_REQUIRE_GPU=1 cargo nextest run -p lumap-render
Summary [   3.989s] 108 tests run: 108 passed, 0 skipped
$ cargo nextest run -p lumap-app looks_tests content_tests
Summary [   8.065s] 33 tests run: 33 passed, 1288 skipped
```

- The one failure is `tests::another_room_light_draws_only_what_it_changes_again`, which draws a plain
  colour and a quote widget and no look. It was not run on the base, so whose it is is not shown.
- Every all-looks test passed, the flash count at speed 10 and the cost comparison among them.
- Cost: 1.22 ms a frame in `generator_costs`, in the test build and not a release build (the
  others: 0.00 to 7.59 ms).
- Drag: its drag test moves the dial in 30 steps in a second (and once slowly, 18 steps in 3.6 s, at speed 10) and counts rises of a tenth of full light for each pixel: 3 at most.
- Not done: nobody has looked at its picture, on a screen or on the rig.
