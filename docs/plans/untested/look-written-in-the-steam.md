# look-written-in-the-steam

Written 2026-12-22, not built or run. The first stand-alone part: the look without words. It draws
a heart, a smile and a flower, which is what the to-do asks for "with no text set".

## Files changed

- `crates/lumap-sources/src/generator/library/written_in_the_steam.rs` (new): the drawing and its tests.
- `crates/lumap-sources/src/generator/library/mod.rs`: the `mod` line, an arm in `render` and one in `render_dialled`.
- `crates/lumap-core/src/project/source_types.rs`: `GeneratorKind::WrittenInTheSteam` (`written_in_the_steam` in a file).
- `crates/lumap-core/src/project/generators.rs`: `ALL` (64), `dial`, `dial_sets_its_length`, `category` (Romance), `label`.
- `crates/lumap-core/src/looks.rs`: one `Look`, last of the Romance group.
- `crates/lumap-core/src/looks/occasions.rs`: found by "valentine", "love", "romantic", "date".
- Pinned lists and counts: `crates/lumap-core/src/looks_tests.rs` (60 looks), `crates/lumap-core/src/project/tests.rs` (64 kinds), `crates/lumap-core/src/project/dial_tests.rs` (who has a dial), `crates/lumap-app/src/editor/ui_tests/content_tests.rs` ("Romance (3)").
- `crates/lumap-app/src/editor/ui_tests/looks_tests.rs`: one new test.
- `todo/look-written-in-the-steam.md`: rewritten to what is left.

No `SCHEMA_VERSION` bump: an old file never holds the new kind, nothing it does hold is read
differently, and the dial is the optional field that is already there. An older lumap cannot open a
show that uses the look, as with every look added before it.

## Tests written

`cargo nextest run -p lumap-sources generator::library::written_in_the_steam`

- `strokes_appear_in_order_and_nothing_clears_before_the_finger_comes`
- `drops_run_down_from_the_lines_and_stay_on_the_surface`
- `the_mist_is_low_and_only_a_bead_of_water_is_brighter` (the white and brightness assert)
- `no_point_brightens_more_than_three_times_a_second_at_full_speed`
- `the_mist_creeps_back_and_it_starts_again_without_a_jump`
- `the_dial_is_the_minutes_the_mist_takes_to_come_back`
- `moving_the_dial_starts_it_again_from_plain_mist`
- `dragging_the_dial_end_to_end_in_a_second_is_no_flash`
- `music_fills_the_bead_and_a_beat_alone_changes_nothing`
- `it_draws_the_same_picture_twice_and_fits_any_shape` (determinism and size)

`cargo nextest run -p lumap-app written_in_the_steam_goes_on_the_chosen_surface_and_one_undo_takes_it_off`

Existing tests this look meets, and why it should pass them:

- `flash_tests.rs`, `no_generator_flashes_more_than_three_times_a_second_at_any_speed`: the mist is
  at most 0.32 as brightness, 0.084 of full light as that test counts light, and lines go down from
  there to black. A flash there needs a swing of 0.1. Only the beads are brighter, and they are far
  smaller than one of its 64 places, of which a quarter would have to flash.
- `wall_tests.rs`, `no_look_jumps_where_its_loop_comes_round` (12 s, 20 s): the finger moves on
  evenly at both. Its own loop end is in the look's test. `a_scene_from_a_tall_photograph_is_drawn_tall`: it keeps the square native size.
- `generator/mod.rs`: `every_generator_is_deterministic_and_consistent` (the finger touches at
  0.8 s, so 1.25 s and 2.3 s differ; the tint goes through `Canvas::shade`),
  `no_generator_costs_many_times_what_the_others_do`, `silence_draws_every_look_as_it_always_has`,
  `a_picture_is_drawn_at_the_shape_it_is_asked_for`.
- `helpers_tests.rs`: `told_nothing_...` and `a_dial_at_its_default_...` (the dial counts whole
  minutes, so its default is exactly 4 whichever way it is reached).
- `generator/looks.rs`, `the_look_generators_render_...`: counted as drawn in `library/`.
- lumap-core `looks_tests.rs`, `looks/occasions_tests.rs`, `project/tests.rs`,
  `project/dial_tests.rs`, `project/flashing.rs`: unique name, one label, the lists above.
- `parity_all_content.rs`, `all_45_looks_render_end_to_end...`: the mist lights every pixel of the surface.

## To check by hand in the app

- Library, Looks, Romance: the tile "Written in the steam" shows grey mist with a heart half drawn.
- One click puts it on the chosen surface; Undo takes it off.
- Its settings show Speed, Tint, Move with the music, and "Mist comes back after, in minutes"
  (1 to 15, starts at 4). At 1 and speed 1, it all starts again after a minute.
- On a wide wall the three pictures stand in a row, on a door one under the other.

## To check on the real rig

- On a panel or a mirror-sized surface: is the mist soft and low enough in a dark bedroom, and are
  the clear lines easy to read from across the room?
- Does the finger go at a believable speed, and does the bead of water read as water?
- Does the mist stop exactly at the surface's real edges?

## Least sure of

- A Python copy of the geometry was run to look at the picture and tune it, with flat mist in
  place of the noise. In it no point rose more than twice in a second at speed 10, and the probes
  of the stroke-order test held. The Rust was not run; the copy may differ from it.
- "Rise" is measured as a tenth of full brightness (26 of 255) up from the last low. Smaller
  wobbles are not counted.
- The still mist is kept for eight sizes, each size always in the same place. Two sizes that
  share a place work it out again on every frame: two noise lookups a pixel, on one thread.
  Not measured.
- `Canvas::dots` holds three values a pixel and this look uses two of them, to reuse the buffer.
- Moving the dial starts it again from plain mist (`GeneratorKind::dial_sets_its_length`), so
  what was drawn goes at once, not eased. It is a person's own act and never a flash (the mist is
  under a tenth of full light).
- At Speed 0 to 4 in the app the writing takes 21 s down to 5 s; over OSC it can go to 10.
- Lines a compiler or clippy might stop at: the closures in `draw` that borrow `pane`; `a.1 .1` in `drop_from`.
- The offline helper that picks looks by the words of their blurb now has one more blurb with
  "mirror", "window" and "door" in it. Its scoring was read; its tests were not.

False or stale in the to-do:

- "a new file in `crates/lumap-sources/src/generator/`": new looks live in `generator/library/`.
- The blurb it gives says "Type the words in its settings". There is nowhere to type them, so the
  blurb here does not say it.
- `docs/reference/whats-new/0-17.md` does not exist yet.
- "With music each letter begins on a beat" cannot be done by a look today: it is told how hard a
  beat hits now, not when the beats fall. The bead of water swells with the slow body of the music.

## Left on the to-do

Words of your own (`looks-short-text`), the hand-drawn alphabet, wrapping and refusing long text,
letters on the beat, the try-out card, the preview still, and the measured cost. The to-do says so.

## Line for the looks page

**Written in the steam**: a finger nobody has draws a heart, a smile and a flower on fogged glass,
drops run down from the lines, and after a few minutes the mist has covered them and it starts again.

## Second reading

Read 2026-12-22 by someone who did not write it; nothing built or run. Every name, signature and
visibility in the diff was opened, the exhaustive matches over `GeneratorKind` (`category`,
`label`), every pinned count and list, and the bodies of the tests that go over every look.

Changed:

- The dial goes through `library::render_dialled`; `helpers.rs` is the base's, untouched. `draw`
  is `pub(super)` and the `mod` line is plain.
- `MIST` tops out at 0.32, not 0.34: 82 of 255 is 0.084 of full light, about 15 % under the 0.1
  that counts as a flash (it was 0.095, 5 % under). `the_mist_is_low_...` asserts the sum.
- `STILL` is eight `TimedLayer`s picked by the size, so surfaces of different shapes and a Library
  tile seldom make each other work the mist out again. New logic, one line.
- `dial_sets_its_length` names this look: a moved dial starts it again from plain mist instead of
  cutting to an unrelated moment. It begins calmly: still mist, 0.8 s before the finger comes.
  Two new tests: one move, and a drag end to end in a second, three minutes in, at speed 10. The
  rises are counted a pixel at a time (`most_rises`, taken out of the full-speed test), which is
  stricter than `flash_tests.rs`: the mist alone never reaches that test's threshold.

The four checks:

1. FLASH: the mist and the lines swing by at most 0.084 of full light, under what counts. Only the
   beads pass it. A Python copy of the geometry, with random mist, at speed 10 (the most the app
   takes) under swelling bass, at 64x64, 256x256, 341x192 and 181x362: no pixel rose by 26 of 255
   more than twice in any second, and at most 0.2 % of the picture was over the mist. The flash
   test needs a quarter of the picture. A beat alone changes nothing.
2. WHITE: `BRIGHTEST` caps every pixel at 0.75, the mist at 0.32; both are asserted.
3. EASING: lines grow, beads fade in and out, the mist closes over about 200 s at the default.
   At the loop's end the lines are covered and both sides are plain mist; the last drop's shine is
   gone at 34.2 s, before `BACK` (36). Only a moved dial cuts, to plain mist.
4. LOOPS: the counts agree (60 looks, 64 kinds, dial list in `ALL`'s order, "Romance (3)"); the
   look is in Romance, animates between 1.25 s and 2.3 s, keeps tint and alpha, and is a still
   mist at 24x24 bright enough for the parity test. `occasions_tests.rs` holds: the blurb has none
   of the words its exact searches use.

Most likely to be rejected by a build: `[const { TimedLayer::new() }; SIZES]` in a `static`, and
clippy over the closures in `draw`.

Verdict: ready for the proving lane.

## Third reading

Read 2026-12-22 by someone who wrote none of it: the second reader's lines, up to 569abed. Nothing
built or run. No code changed.

- `STILL`: `TimedLayer::new` is a `const fn` over `Mutex::new(None)`, and the type is `Sync`. An
  inline `const` repeated in an array has been stable since Rust 1.79. The index is a `usize`.
- Two sizes in the same place: `TimedLayer::get` compares the width and height and works the mist
  out again when they differ, under its lock, and hands back its own `Arc`. A layer of the wrong
  size cannot come out, so neither can an index past its end. The price is time only.
- The dial: both tests go through `FrameSource::configure`. Without the `matches!` in
  `dial_sets_its_length` both would fail. For the drag, the lines' brightness was worked out by a
  small Python copy of the formula: 4 or 5 rises in the second, against the 3 allowed.
- `most_rises`: the `within` closure holds only a shared borrow, so it is `Copy` and may be moved
  into the inner closure of `flat_map`.
- `render` (dial `None`) and `render_dialled` at the default both come to 4 minutes.

Left: a dial moved in steps under a second apart at a high speed can show the first bead again at
each step. It is far under a hundredth of the picture, so not a flash as `flash_tests.rs` counts
one, but no test covers it.

Verdict: ready for the proving lane.

## Proving

2026-12-22, by the proving lane, with six other looks on `crew5/integration-1`. It compiled and passed
clippy as it came; nothing in the look was changed.

```
$ cargo nextest run -p lumap-sources generator::library::written_in_the_steam
Summary [   0.173s] 10 tests run: 10 passed, 1129 skipped
$ cargo nextest run -p lumap-app written_in_the_steam_goes
Summary [   0.787s] 1 test run: 1 passed, 1320 skipped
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
- Cost: 1.03 ms a frame in `generator_costs`, in the test build and not a release build (the
  others: 0.00 to 7.59 ms).
- Drag: its drag test moves the dial end to end in 58 steps in a second at speed 10 and counts rises of a tenth of full brightness for each pixel: 3 at most.
- Not done: nobody has looked at its picture, on a screen or on the rig.
