# Two birds on a wire

Written 2026-12-22, not built or run. The look is drawn, registered and in the Library list. Its
dial is not: see "Left on the to-do".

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

**A line another file needs before the tests can pass.** In
`crates/lumap-sources/src/generator/looks.rs`, the test
`the_look_generators_render_and_the_first_batch_kinds_do_not` does not know the `library` folder,
so it fails for this look and for every other one put there. Its `elsewhere` chain needs, once for all of them:

    .or_else(|| super::super::library::render(kind, 1.0, c, [1.0; 4], quiet))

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
   - `project/dial_tests.rs`: it has no dial yet, so the list of dials stands.
   - `project/flashing.rs`: no rate, so any speed is left as set.
   - `generator/mod.rs`: the same picture twice; 1.25 s and 2.3 s differ (breathing, and the light
     coming up); tint and alpha come from `Canvas::shade`; any shape; silence is the plain picture,
     because a quiet pulse gives no bob.
   - `flash_tests.rs`: point 1. `wall_tests.rs`: 12 s and 20 s are ordinary moments inside a slot;
     its native size is square.
   - `helpers_tests.rs`: with no dial it is drawn as `render_live` draws it.
   - `parity_all_content.rs`: lit at its first moment, on a 64 by 36 picture (counted by hand, see
     "Least sure of").
   - the app's `content_tests.rs` pins "Romance (2)": one more reason it is in Nature.
   - `generator/looks.rs`: fails until the line above is added.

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
  look is at a third of its light. By hand it is about 60 (the wire's 54 columns and the birds).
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

- **The dial**, "How long it takes (2 to 120 minutes)". The drawing already takes the minutes; four
  places have to let them through, together, or the slider would do nothing:
  - `generators.rs`, in `dial`:
    `Self::TwoBirds => Some(Dial { label: "How long it takes (2 to 120 minutes)", range: (2.0, 120.0), default: 28.0 / 118.0, whole: true }),`
  - `two_birds.rs`: make `draw_over` `pub(in crate::generator)`; `library/mod.rs`: `pub(super) mod two_birds;`
  - `helpers.rs`, in `render_tuned` (and `library` in its `use super::{..}`):
    `(GeneratorKind::TwoBirds, Tuning { dial: Some(_), .. }) => library::two_birds::draw_over(t, Canvas::new(width, height), color, pulse, kind.dial().map_or(30.0, |d| d.value(tuning.dial))),`
  - `dial_tests.rs`: `GeneratorKind::TwoBirds` after `Stars` in the list of dials.
- Starting from far apart when it is put up mid-show (`generator/mod.rs`: a look with a beginning
  would start its phase at its first frame), and when a cue brings it in again.
- The pictures: `render_look_previews`, renders at door, shelf and square shapes, and looking at them.
- Frame time, measured.
- The counts and words in the docs ("63 patterns", "fifty-nine"), `docs/design/looks.md`,
  `CHANGELOG.md` and what's new.
