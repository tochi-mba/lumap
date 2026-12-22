# Anniversary drawn properly (part 1 of looks-drawn-ones-rebuilt)

**PARKED by the last reader: do not merge.** Four rises in a second were counted, where three are
allowed. See "Last reading" at the end; it corrects the counts in the table below.

Written 2026-12-22, not built or run. The to-do named five looks; this is the first, Anniversary
(`GeneratorKind::Hearts`). The other four are to-dos of their own. The counts below come from a
throwaway Python copy of the old and the new drawing, not from lumap.

## Files changed

- `crates/lumap-sources/src/generator/hearts.rs` (new): the look.
- `crates/lumap-sources/src/generator/hearts_tests.rs` (new): its tests.
- `crates/lumap-sources/src/generator/looks.rs`: its old arm is one call; `mod hearts` is declared
  here with a `#[path]`, because `generator/mod.rs` is another crew's.
- `todo/looks-drawn-ones-rebuilt.md` trimmed; `todo/looks-kaleido-coloured-glass.md`,
  `todo/looks-disco-five-hues.md`, `todo/looks-plasma-in-colour.md` and
  `todo/looks-radar-fault-found.md` added.

Name, kind, tint, saved form, category, blurb: unchanged. No schema bump.

### What changed on the wall

- Real hearts: two half-round lobes, a notch, straight sides to one point. Each is 0.21 to 0.25 of
  the surface's short side wide (they were about 0.1 to 0.2).
- They rise in lanes about 0.3 wide, so none overlaps another or is cut by a side of the surface.
  A wide wall gets more lanes, a tall door more hearts in each. The old ones numbered fourteen on
  every shape, so a shelf had a few specks far apart.
- They still beat together 1.1 times a second, by growing taller, not wider (see below).
- Colour: the fill is the tint, with a small glint on the left lobe.

### The old look was not safe, and what was done

Rises of a tenth of full light in the worst second (places are an eighth of the short side):

| | a place | a single pixel |
|---|---|---|
| old, speed 10, no music, its own tint | 4 | 5 |
| old, speed 10, no music, white tint | 4 | 7 |
| old, speed 10, music jumping every frame, white tint | 10 | 11 |
| old, speed 1, music jumping every frame, its own tint | 15 | 15 |
| as first written, speeds 10 and -10, quiet, jumping and random music, both tints | 3 | 3 |
| after the second reading, the same, and 0.8 grey and pure red | 2 | 2 |
| after the second reading, speed 1, music jumping every frame, both tints | 1 | 1 |

- Hearts crossed each other's columns, so a place could be passed four times a second. Now three
  hearts in one lane take more than a second to pass a place at speed 10 (asserted).
- The beat made each heart wider and narrower eleven times a second at speed 10. It now only
  stretches upwards, slower than the slowest heart rises (0.068 against 0.073), so no edge turns back.
- The music dims a look's tint by up to three tenths before the look sees it. The fill's light now
  grows by equal steps as the tint's light doubles, so that dip is at most 0.089 of full light.

**It is dimmer.** The fill at its own tint gives 0.22 of full light; the middle of an old heart gave
0.30. White gives 0.35, was 1.0. A tint under 0.11 of full light is drawn as it was. Over the whole
picture, at its own tint and averaged over 40 s, it gives about 64 % of the light it did (72 % before the hearts were
set further apart). Any fill
over about 0.18 that follows the tint in step flashes with the music, so some of this cannot be avoided.

## Tests written

`cargo nextest run -p lumap-sources generator::looks::hearts`:

- `the_rise_count_sees_a_flash_and_not_a_flicker`
- `no_place_brightens_more_than_twice_a_second_at_any_speed_with_any_music`
- `dragging_the_tint_from_black_to_white_while_it_runs_does_not_flash`
- `a_third_heart_never_comes_within_a_second_and_the_beat_never_turns_an_edge_back`
- `the_music_is_never_a_tenth_of_full_light_whatever_the_tint`
- `every_heart_has_two_round_lobes_and_one_point_on_a_door_a_square_and_a_shelf`
- `a_heart_is_the_colour_it_is_tinted_and_never_white`
- `they_all_beat_together_and_rise`

The tests that go over every look, by reading (`cargo nextest run -p lumap-sources generator::`):

- `flash_tests.rs`: at most three passes a second at speed 10, and no music there. No rate in
  `flashing.rs`, as before, and it needs none.
- `wall_tests.rs`, `water_fire_and_sky_are_black_where_nothing_burns_or_shines`: unchanged. It wants
  over half the picture black (the copy says 0.77 to 0.81) and a red of 255 under a white tint: the
  glint gives it (255, 160, 160).
- `wall_tests.rs`, `no_look_jumps_where_its_loop_comes_round`: there is no loop; hearts are
  numbered without end. `a_scene_from_a_tall_photograph_is_drawn_tall`: still square until told.
- `generator/mod.rs`, `every_generator_is_deterministic_and_consistent`: nothing but the time, size
  and tint goes in; a tint without red gives none; the tint's alpha goes straight through.
  `silence_draws_every_look_as_it_always_has`: the same call. The cost test: one heart a pixel is
  looked at, where fourteen were.
- `looks.rs`, `the_look_generators_render_and_the_first_batch_kinds_do_not`: still drawn from there,
  and a white fill is 160 of 255 against the 40 asked for.
- `crates/lumap-render/tests/parity_all_content.rs`: hearts are on the wall at the first moment.

## To check by hand in the app

- **Golden that changes, on purpose:** `tests/golden/looks.main.png` (case `looks`, the tile in the
  bottom row, second from the left). `software_matches_goldens` fails until it is drawn again. Only
  that tile may differ. No other golden case shows this look, and no pinned test was changed.
  - The branch of `looks-use-timed-and-relief` (the bricks) changes the same picture's top right
    cell. Merge both first, then draw it again once.
  - `UPDATE_GOLDENS=1 cargo nextest run -p lumap-render software_matches_goldens` writes every
    golden, not one: afterwards `git status tests/golden` must name `looks.main.png` only. Any other
    file it changed is a fault to look into, never to commit.
  - Look at the picture before committing it: hearts in that tile, bricks in the top right, the rest
    as it was.
- `render_look_previews`: look at `docs/images/looks/hearts.png`, and copy it to the site.
- The Library's tile: do they read as hearts that small?
- On a door, a square and a shelf: whole hearts, none stretched, none touching.
- Speed 0.2, 1 and 10; tints rose, white, blue, gold; "Move with the music" on.
- `generator_costs` in release, before and after: not measured.

## To check on the real rig

- **It is dimmer than it was, on purpose, and that is the owner's to judge.** At its own tint a
  heart gives 0.22 of full light (the middle of an old one 0.30) and the whole picture about 64 % of
  what it gave. Tinted white a heart gives 0.35, where it gave 1.0.
- Hearts tinted white carry a small pink spark on the left lobe (it was near white). Is that wanted?
- It comes with the blend "Screen": over another lit picture the two add up, and neither the
  brightness nor the count of rises is bounded by this look. Look at it over a bright, moving one.
- The hearts rise slower than they were first written here, by about a fifth to a quarter. Too slow at
  speed 1?
- From 3 m: a heart at a glance? Is it bright enough in the light the room will have?
- Does a heart that throbs upwards read as a beat?

## Lines the lane must add

- `CHANGELOG.md`: "Anniversary has true hearts, larger, in lanes that fit any surface, and is calm at
  every speed and with music. It is a little dimmer. Old shows show the new drawing."
- No new words for the glossary: the label and the blurb are the same.

## Least sure of

- Nothing was compiled. Most worth a compiler's eye: `#[path = "hearts.rs"] mod hearts;` inside
  `looks.rs`, the paths `super::super::canvas` and `super::super::hash` from there, and the
  `super::super::super` in the tests.
- Clippy pedantic, by eye only.
- Laid over another lit picture (it comes with "Screen") the sum is not bounded here.
- The colours of a tint shift slightly: light is scaled, not the stored value.
- The rise tests draw 3240 small pictures in an unoptimised build: seconds, by guess.

## Left on the to-do

- Everything the lane proves: the golden, the preview and its copy on the site, the cost, the changelog.
- Kaleido, Disco floor, Plasma and Radar: `looks-kaleido-coloured-glass`, `looks-disco-five-hues`,
  `looks-plasma-in-colour`, `looks-radar-fault-found`.
- Every look that has no answer of its own to the music is dimmed the same way by `render_live`, and
  a bright one will flash with a hostile pulse as this one did. That is for whoever holds
  `generator/mod.rs` and `pulse.rs`, not for each look.

### Claims in the to-do that are not so

- "`generator/mod.rs` (924 lines)": 944. "`looks.rs` (560 lines)": 561.
- "`render_look_previews` writes every look": it leaves out the Classic ones, so not Plasma or Radar.
- "Disco: ... step on the beat" as something to add: the tiles already change twice a second, or on
  the song's beat; what is missing is the hues and the waves.
- That the picture alone was at fault: the old hearts passed three rises a second (table above).

## Second reading

Read 2026-12-22 by an agent that did not write it. Read and counted with a throwaway C copy of the
drawing; not built, not run.

### Changed

- `hearts.rs`: the glint. It was at full strength for any tint whose strongest part is 0.7 or more, so
  under a duller one the music took up to 0.42 of full light from it at once: with 0.8 grey a pixel
  rose five times a second (counted again: true). It now goes through the same curve as the fill
  (`eased`, taken out of `ink`; `glint` is new): at most 0.089 for any tint. The price: on white
  hearts it is a small pink spark (255, 160, 160), no longer near white. On the look's own tint it is
  what it was.
- `hearts.rs`: hearts in a lane are 0.54 apart (0.5) and rise 0.073 to 0.082 a second (0.09 to 0.11),
  so a third cannot reach a place within 1.008 s of the first at speed 10. It was three rises, the
  limit; it is two. The fill is as the writer left it; 11 % less light in all, because there are
  fewer hearts.
- `hearts_tests.rs`: the counts now demand two, not three, also with 0.8 grey and pure red; the
  spacing test asks it of a third heart; the music's step is asserted for the glint too; the glint's
  green is held under 165 (it was 218).
- This page: the golden, the rig, the numbers.

### The four checks

- **FLASH.** The shared dip is not avoided. `render_live` still multiplies the tint by `pump()`, 0.7
  to 1, on any frame, and this look has no answer of its own in `moving`. What it does is draw the
  dimmed tint on a curve: 0.7 of a tint is at least 0.448 of its light, and the curve makes that a
  step of 0.11 x ln(1 / 0.448) = 0.088 of full light, under the tenth that counts. Over 68,921 tints,
  each at seven depths of the pump: 0.0883 the fill, 0.0885 the glint. Counted with the copy, a pixel
  and a place, speeds 1, 4, 7, 10 and -10, tints white, own, 0.8 grey, 0.72 grey (not at 7) and red,
  at 1:1, 1:2 and 4:1, music none, jumping every picture, every third, and at random: two at most,
  with one exception: at 4:1 a place an eighth of the *width* spans two lanes, and had three at speed
  10 with a white tint. That is the limit, not over it. The beat only stretches a heart, at 0.068 a
  second at most against 0.073, so no edge turns back.
- **WHITE.** No pixel is white. The fill is 160 of 255 under a white tint; the glint, under a
  hundredth of the picture, has full red only. Both asserted. Over half the picture is black.
- **EASING.** Hearts come in and leave through the soft dark edge (0.06 of the short side). There is
  no round and so no seam: hearts are numbered without end, and time only slides them. A new speed
  carries on through `Phase`. The look has no dial.
- **LOOPS.** Read against the tests that go over every kind: `flash_tests.rs`, `wall_tests.rs` (black
  share 0.78 to 0.81, red 255, in the copy), `every_generator_is_deterministic_and_consistent`,
  `silence_draws_every_look_as_it_always_has`, the one in `looks.rs`. None needs changing.

### Also read

- `#[path = "hearts.rs"]` in `looks.rs` resolves from the folder `looks.rs` is in, so it is
  `generator/hearts.rs`; the same for the tests. `super::super` from `generator::looks::hearts` is
  `generator`, whose private `hash` and `canvas` it may use. No type, borrow or pedantic fault seen.
- Hearts, in the copy at 1:2, 1:1, 16:9 and 4:1 and looked at: two lobes, one point, not stretched,
  none cut by a side, none touching. They do cross the top and the bottom, fading.
- The four new to-dos are well formed; `python scripts/todo.py check` passes.

### Risks left

- The rule for photosensitive epilepsy has a second part, for saturated red, that `flash_tests.rs`
  does not measure. A pure red tint with music that jumps more than three times a second would break
  that part, here and in every look dimmed by the pump. The look's own rose is not a saturated red.
- `looks-use-timed-and-relief` brings a rise counter of its own, `generator/rises.rs`. Once both are in,
  the one in `hearts_tests.rs` could use it.
- The copy has no dither. By reading, that is half a step of 255, too little to take 0.0885 to a tenth.
- Most likely to be rejected by a build: a pedantic lint missed by eye.

Verdict: written for the proving lane, but about thirty lines of the drawing and its colour are the
second reader's own. **One more reading** of `eased`, `glint` and the spacing, then the lane.

## Last reading

Read 2026-12-22 by an agent that wrote none of it, with its own throwaway C copy of `hearts.rs` (the
dither and the rounding to bytes included). Not built, not run. **Verdict: PARK.**

### Why

Two claims above are not so. Both faults need speed 10, a white tint and some minutes of running;
the counts above, and the tests, look only at the first seconds.

- **A place has four rises in a second at 4:1, with no music at all.** An eighth of the width is half
  the short side, and a lane is 0.30, so a place takes in two or three lanes, not one. Neighbouring
  lanes are about half a space apart, 1.4 to 1.5 hearts a second each: about three a second together,
  and four in one second when their places drift together. At 128 by 32 the first is 421 s in; at 512
  by 128, the size the app draws a 4:1 surface, it is there too, at 30 pictures a second and at 60.
  One such second, a place's light: 0.040 0.022 **0.130** 0.022 **0.131** 0.015 **0.149**, after a
  first rise to 0.134.
- **A pixel has four rises in a second with music jumping every picture**, at 1:1, 64 by 64, 60
  pictures a second, and three at 30 (1:1, 1:2, 16:9). The music's step alone is under a tenth, but
  the edge or the glint arriving in the same moment takes it over: 0.337, 0.235, 0.352. One heart
  is then two rises, and two hearts pass in a second.

In fairness: `flash_tests.rs` counts whole flashes, up and down, over a quarter of the picture. By
that measure no place had more than three in the seconds looked at, and the quarter had two, so
that test would pass. This is a park by the rule for a single place, not a failed gate.

### The tests a builder should write first

Both fail on this drawing, by the copy. Cure the drawing only after.

1. `a_wide_shelf_never_brightens_a_place_four_times_a_second_minutes_in`: 512 by 128, white,
   `AudioPulse::QUIET`, 90 pictures at `t = 4220 + i / 30 * 10`; places are eighths of the width and of
   the height, every pixel averaged; at most three `rises`. It gets four (row 1, column 5). At 128 by
   32 from `t = 4195` also four, in the same place (from 0). `worst` in `hearts_tests.rs` does not see it: its
   places are squares of eight pixels.
2. `music_that_jumps_while_a_heart_arrives_does_not_add_a_rise`: 64 by 64, white, `hostile(i)`, 72
   pictures at `t = 5648 + i / 60 * 10`, `rises` told 60 pictures a second; at most three a pixel. It
   gets four at pixel 31, 56.

Then both over at least half an hour of show time in a copy, not only at these moments.

### The checks

- **Compile, by reading.** `#[path = "hearts.rs"]` and `#[path = "hearts_tests.rs"]` both resolve in
  `generator/`; the `super` paths reach `generator`, `canvas` and `hash`; nothing is unused after the
  second reader's edit; the casts are ones the workspace allows. No pedantic fault seen.
- **The music's step.** True. 531,441 tints, seven depths of the pump: 0.0883 the fill, 0.0886 the
  glint, 0.0894 a pixel part fill and part glint (pure green), 0.0928 after rounding to bytes. It is
  a bound on the music alone, not on the music and movement together (above).
- **Rises, the worst second.** Up to half an hour of show, speed 10 but where it says:

| | a pixel | a place (eighths of the picture) |
|---|---|---|
| 4:1 white, no music / jumping / random | 2 / 2 / 2 | **4 / 4 / 4** |
| 4:1 white, jumping, 60 pictures a second | 3 | **4** |
| 4:1 white, jumping, speed -10 | 2 | **4** (its 16 sampled points; 3 over every pixel) |
| 4:1 white, jumping, speeds 7 / 5 / 4 / 1 | 3 / 2 / 1 / 2 | 3 / 2 / 2 / 1 |
| 4:1 grey / own / red, jumping | 2 / 2 / 2 | 3 / 2 / 2 |
| 3:1 and 2.5:1 white, jumping | 2 | 3 and 2 |
| 16:9 white, jumping, 10 / -10 | 3 / 3 | 3 (points; 2 over every pixel) |
| 1:1 white, jumping, 10 / -10 / 60 pictures | 3 / 3 / **4** | 2 |
| 1:1 white, jumping, speeds 4 / 1 | 2 / 2 | 1 |
| 1:2 white, jumping | 3 | 2 |

- **The 1.008 s.** True of one lane at any picture rate and any shape: the spacing and the speed do
  not depend on the number of lanes, and rounding only makes a lane wider. It leaves out the soft edge
  (0.008), which would take the bare sum to 0.998 s, but the sum is of a worst case no point meets:
  no pixel had a third heart in a second without music. It says nothing of a place over several lanes.
- **Tests.** Every changed assert is tighter: three rises to two, two more tints, a third heart for a
  fourth, the glint's step and its cap added, its green 218 to 165. The bright-pixel count moved from
  green to red, which it had to: green can no longer pass 170. None is weaker. They look at three
  seconds from the start, which is why they would pass.
- **Light.** 64 % of the old picture's light over 40 s: counted again, true.
- **Goldens.** Right: only the case `looks` shows this look (surface `s13`, bottom row, second from
  the left), so only `tests/golden/looks.main.png` may differ, drawn once after the bricks too.

### Changed

Two comments at the head of `hearts.rs` that promised what is refuted here, two lines for the rig, and
this page. No behaviour.
