# Two birds on a wire

Written 2026-12-22, not built or run. The look is drawn, registered and in the Library list. Its
dial was wired by the second reader: see "Second reading".

## Files changed

- `crates/lumap-sources/src/generator/library/two_birds.rs` (new): the look.
- `crates/lumap-sources/src/generator/library/two_birds_tests.rs` (new): its tests.
- `crates/lumap-sources/src/generator/library/mod.rs`: the `mod` line and the arm.
- `crates/lumap-core/src/project/source_types.rs`: `GeneratorKind::TwoBirds` (`two_birds` in a file).
- `crates/lumap-core/src/project/generators.rs`: `ALL` (63 to 64), category (Nature), label, `has_beginning`.
- `crates/lumap-core/src/looks.rs`: the look, last of the Nature looks.
- `crates/lumap-core/src/looks_tests.rs`: the count (59 to 60), and its name in the list of looks that move with the music.
- `crates/lumap-core/src/project/tests.rs`: the pinned length of `ALL` (63 to 64).
- `crates/lumap-app/src/editor/ui_tests/looks_tests.rs`: one new test.

No `SCHEMA_VERSION` bump: the kind is one more word a file may use, no older file contains it, and
nothing about an older file is read differently. (An older lumap cannot read a show that uses it,
as with every look added before.)

### The four things about people

1. **Nothing flashes.** The music never touches the light: a beat dips the birds by a twentieth of
   their size, following the beat's phase as a cosine, so it comes round with no jump. Poses are
   eased, one per 8 s slot; at speed 10 that is one in 0.8 s. Breathing at speed 10 is 1.75 times a
   second. So the measure in `flash_tests.rs` (a tenth of full light, over a quarter of the
   picture) has nothing to count, and the kind needs no entry in `flashing.rs`. The one thing that
   can repeat faster than three times a second is a pixel on a bird's outline while it bobs to a
   song that fast; a place an eighth of the picture wide should change by well under a twentieth of
   full light, which `a_beat_changes_no_place_by_enough_to_be_a_flash` measures.
2. **Nothing is white.** The brightest part is the glint of an eye, 0.85 of the tint; more than 85 %
   of the picture is true black. `nothing_is_near_white_and_nearly_all_of_it_is_black`.
3. **It is eased.** The picture comes up over 4 s, from about a third of its light and not from
   black: tiles, renders and `parity_all_content.rs` look at its first moment and refuse a blank
   one. There is no loop: after the end the evening simply goes on. `Start again` is a cut in where
   the birds are, as it is for Tetris, at a third of the light.
4. **The tests that go over every look**, read one by one:
   - `looks_tests.rs`: unique name, ASCII, a look for the kind, label equal to the name, count and
     music list updated. Not in `BEST` or `FEATURED`.
   - `project/tests.rs`: the length of `ALL`, unique labels. The Seasonal list is untouched.
   - `project/dial_tests.rs`: it is in the list of looks with a dial.
   - `project/flashing.rs`: no rate, so any speed is left as set.
   - `generator/mod.rs`: the same picture twice; 1.25 s and 2.3 s differ (breathing, and the light
     coming up); tint and alpha come from `Canvas::shade`; any shape; silence is the plain picture,
     because a quiet pulse gives no bob.
   - `flash_tests.rs`: point 1. `wall_tests.rs`: 12 s and 20 s are ordinary moments inside a slot;
     its native size is square.
   - `helpers_tests.rs`: with no dial, and with it at its default, it is drawn as `render_live` draws it.
   - `parity_all_content.rs`: lit at its first moment, on a 64 by 36 picture (counted by hand, see
     "Least sure of").
   - the app's `content_tests.rs` pins "Romance (2)": one more reason it is in Nature.
   - `generator/looks.rs`: the base now asks the `library` folder too.

### Claims in the to-do that are not so

- "The dial is `/source/<id>/dial`" needs more than the files it names: the dial reaches a look
  only through `render_tuned` in `generator/helpers.rs`.
- "Put on a wall mid-evening it starts from far apart": no. A new source runs on the show's clock from
  its zero (`Phase::new`), so put up 40 minutes into a show the birds are already asleep, until
  somebody presses `Start again`.
- "Until ... the cue fires again": nothing found in the cues bumps a look's `restart_token`; only
  `Start again` and `/source/<id>/restart` do.
- "Speed of the small movements" apart from the evening's length: a look has one clock, already
  multiplied by its speed, so the speed changes both.
- "The tile shows them larger" is right as a wish, and is done in the drawing: a bird is never under 7 pixels.

### What was done differently from the pitch

- Both birds shuffle, taking turns, four times the shy one and three the other, so that they meet
  in the middle, where the wire hangs lowest. The one who has just moved looks away.
- The wire is a curve worked out column by column; `off_line` draws the legs, beaks, tails and twig.
- The twig is picked up from beside the wire: the bird does not fly off and leave the sleeper.

## Tests written

`cargo nextest run -p lumap-sources generator::library::two_birds`:

- `the_gap_only_ever_closes_until_they_touch_and_stay`
- `both_pairs_of_feet_stay_on_the_wire_while_it_sags` (measured on the picture, at 0, 50 and 100 %)
- `never_two_things_at_once_and_every_pose_is_seen`
- `one_falls_asleep_on_the_other_only_once_they_touch_and_the_twig_comes_after`
- `with_music_both_bob_and_the_shy_one_is_late`
- `a_beat_changes_no_place_by_enough_to_be_a_flash`
- `nothing_is_near_white_and_nearly_all_of_it_is_black`
- `it_comes_up_softly_and_nothing_ever_pops`
- `the_same_moment_is_the_same_picture_at_any_shape`
- `start_again_puts_them_far_apart`
- `the_dial_sets_how_long_the_evening_lasts` (second reader)
- `the_dial_dragged_mid_evening_holds_their_beginning_and_never_flickers` (third reader)
- `a_rise_is_counted_once_and_small_ones_not_at_all` (third reader)

`cargo nextest run -p lumap-app two_birds_go_on_the_chosen_surface_and_start_again_from_their_settings`

And the ones that go over every look: `cargo nextest run -p lumap-core`,
`cargo nextest run -p lumap-sources generator::`, `cargo nextest run -p lumap-render --test parity_all_content`.

## To check by hand in the app

- The tile in the Library: two birds, not two blobs. It has the music badge.
- On a wide shelf, a square and a door: the birds are whole, with room above their heads.
- `lumap render` at the start, at 15 minutes and at 31 minutes, and look at the pictures.
- At speed 10 the whole evening takes three minutes: watch it through, the last touch, the sag, the sleep
  and the twig above all. Then `Start again`.
- With a song: both bob, the right one a little late.
- What a frame costs in a release build at 960 by 540: not measured. It should be far under 8 ms (a
  few pixels a column for the wire, a box round each bird, and one look at a layer for every pixel).

## To check on the real rig

- From the sofa, are the birds big enough (their body is about a twelfth of the surface's short side)
  and does the faint body show at all, or only the rim and the breast?
- Does the wire look hung from the panel's own corners? Its last 6 % fades out, as every look does
  at its edge.

## Least sure of

- Nothing was compiled. Lines a compiler or clippy might refuse: the `const fn pose` used by the
  constants above it; the `match n - slots` with a constant as a pattern beside guards;
  `draw_bird`, which has seven arguments, the most clippy allows.
- `parity_all_content.rs` needs more than 20 lit pixels of 64 by 36 at the first moment, when the
  look is at a third of its light. By a sketch of the same formulas it is about 34 (see "Second reading").
- The tolerances in the tests (3 pixels for the feet, 5 % between two frames, a twentieth of full light in a
  beat) were worked out by hand, not measured.
- The bob follows `beat_phase`, which is 0 until a tempo is known: until then the birds sit a
  little lower and do not bob.
- The proportions were looked at only in a throwaway sketch of the same formulas outside the
  repository, before the wire's curve was made a little rounder.
- The assistant's choice of looks by the words of a description (`assistant_tools.rs`) may now offer
  this one for "window", "panel" or "evening"; its tests were not read.

## Line for the looks page

**Two birds on a wire**: two small birds on a sagging wire, far apart at dusk, shuffle together over
half an hour until one falls asleep on the other.

## Left on the to-do

- Starting from far apart when it is put up mid-show (`generator/mod.rs`: a look with a beginning
  would start its phase at its first frame), and when a cue brings it in again.
- The pictures: `render_look_previews`, renders at door, shelf and square shapes, and looking at them.
- Frame time, measured.
- The counts and words in the docs ("63 patterns", "fifty-nine"), `docs/design/looks.md`,
  `CHANGELOG.md` and what's new.

## Second reading

Read 2026-12-22 by an agent that did not write it, after merging `crew5/base`. Nothing was built or
run. A throwaway Python copy of the look's formulas, outside the repository, gave the numbers below;
they are a sketch's, not the program's.

**Checked as a compiler:** every import, visibility, signature and field; `const fn pose` does no
arithmetic, it only fills a struct; `TWIG_SLOT` is an `i64` constant, so a legal pattern, and the arms
beside it that share a body have guards, which clippy leaves alone; `draw_bird` has seven arguments
and `clippy.toml` allows eight; no `match` over `GeneratorKind` in the workspace is left without an
arm; the pinned music list is in the order of `LOOKS`; the UI test's names, `Selection` included,
come in through `super::*`.

**Fixed or added:**
- The dial: `GeneratorKind::dial` (`project/generators.rs`), its arm in `render_dialled` and `None` in
  `render`'s arm (`library/mod.rs`), and `two_birds::draw` takes the dial, so set at its default and
  unset are one path. Tests: `the_birds_evening_lasts_from_2_to_120_minutes_and_30_unset` and the pinned
  list (`dial_tests.rs`), `the_dial_sets_how_long_the_evening_lasts` (`two_birds_tests.rs`), and the
  slider is looked for by its label in the UI test.
- What this file said about the dial and about `generator/looks.rs` was out of date and is corrected.

**The four checks:**
1. FLASH: no light follows the music. `bob` is a cosine of `beat_phase`, so from just under 1 back to 0
   it is the same place at the same slope: no snap. When the ear corrects its beat, or the sound stops,
   the phase itself may jump; the bird then moves at most a twentieth of its size, about one pixel of
   the picture it is drawn on. In the sketch a whole beat at the loudest changes no eighth-wide place by
   more than 0.006 of full light, against 0.1 for a flash. Poses at speed 10 move only a bird or two, far
   under a quarter of the picture.
2. WHITE: the brightest value is 0.85 (the eye), 217 of 255 in the sketch, and 97 % is black. Asserted by
   `nothing_is_near_white_and_nearly_all_of_it_is_black`.
3. EASING: 4 s up from 0.35 of its light; every pose starts and ends its slot at nothing; no loop. In the
   sketch no thirtieth of a second changes the picture's light by more than 1.4 %. Start again puts the
   clock at 0 (`Phase::put`), so it is a cut back to far apart, at a third of the light, on a person's
   press. Moving the dial also moves the birds at once to where that evening would be.
4. LOOPS: the tests over every look and every kind were read against it; none is expected to fail.
   `parity_all_content.rs` wants over 20 lit pixels of 64 by 36 at the first moment: 34 in the sketch
   (the wall is 341 by 192 there and is read without mipmaps, so the wire shows in only some columns).

**The assistant:** `assistant_tools.rs` pins two prompts, "something for halloween" and "christmas", and
"calm ocean evening"; each has an occasion or a theme, which comes before any description. The blurb
changes none of them, nor any answer pinned in `looks/occasions_tests.rs`.

**For the lead:** `Two birds on a wire` needs an entry in `docs/terms.json` (group "Looks", as *Ink flow*
has) or a line in `docs/ordinary-names.txt` before `cargo xtask check-site-docs` can pass; neither file is
ours to edit. The dial's label is eight words, which that check takes for a message.

**Most likely to be rejected by a build:** the UI test, if the dial's label or `Start again` is not in the
tree where the settings are; then the parity count above.

**Verdict:** ready for the proving lane.

## Third reading

Read 2026-12-22 by a third agent: the second reader's lines, after merging `crew5/base` at 00202ac.
Nothing was built or run. Numbers are from a throwaway Python copy of the formulas, not the program.

**The dial as it was wired:** no fault found. 28/118 kept as an `f32` gives 30 within a millionth and
`Dial::value` rounds it to 30; the tests in `dial_tests.rs` hold; `render` (`None`) and `render_dialled` at
the default are both `draw_over` at 30 minutes; `render_tuned` and `Tuning` are `pub(super)` in
`generator/helpers.rs`, so everything under `generator` sees them, this look's tests included.

**Changed: moving the dial mid-evening.** It used to put both birds at once where the other evening would
have them (the second reading's point 3; no longer so). `GeneratorKind::dial_sets_its_length` now names
`TwoBirds`, so each step of the dial starts the evening again. At its first moment the look is the same
picture for every length from 2 to 120 minutes (nobody has shuffled or poses, a third of the light), so a
drag shows that picture, held, and the light comes up over 4 s when the hand stops.

**Tests added:**
- `the_dial_dragged_mid_evening_holds_their_beginning_and_never_flickers`: ten minutes in, a step at each
  of 30 pictures a second, once end to end in a second and once with an end-to-end pass every 4 pictures.
  No place rises more than three times, every picture is the beginning, and the evening then runs at the
  length left. Against the old behaviour both cases fail, but not for the same reason: in the sketch a
  single smooth drag gives a place only 1 rise (the birds cross it once), and it fails for not being the
  beginning; the shaken slider gives 8 rises, and fails on the count.
- `a_rise_is_counted_once_and_small_ones_not_at_all`, so the count is itself tested.
- `dial_tests.rs`: the birds' dial sets a length, the stars' does not.

**Left, and worth knowing:**
- Steps slower than the pictures let the light start up between them. At speed 1 or 4 that is at most 0.012 of
  full light in any place (steps 0.3 s apart). At speed 10, past what the slider offers, it comes up in 0.4 s
  and a place can swing by 0.08, about four times a second: under the tenth that counts as a flash, and
  only in a bird's own place.
- Any move of the dial starts the evening again, even one too small to change the whole minute, so a MIDI
  fader that trembles would hold the birds at their beginning. The slider's hover text does not say that it
  starts again; that is for the panel, for every such dial.
- The first step of a drag is a cut from the evening to its dim beginning, as Start again is.

**To check by hand:** ten minutes in, drag "How long it takes" slowly and then shake it: the birds should sit
far apart and dim until the hand stops.

**Verdict:** ready for the proving lane.

## Proving

2026-12-22, by the proving lane, with six other looks on `crew5/integration-1`. It compiled and passed
clippy as it came; nothing in the look was changed.

```
$ cargo nextest run -p lumap-sources generator::library::two_birds
Summary [   0.080s] 13 tests run: 13 passed, 1126 skipped
$ cargo nextest run -p lumap-app two_birds_go
Summary [   1.301s] 1 test run: 1 passed, 1320 skipped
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
- Cost: 1.29 ms a frame in `generator_costs`, in the test build and not a release build (the
  others: 0.00 to 7.59 ms).
- Drag: its drag test moves the dial in 31 steps in a second, once end to end and once shaken, and counts rises of a tenth of full light for each of 64 places: 3 at most.
- Not done: nobody has looked at its picture, on a screen or on the rig.
