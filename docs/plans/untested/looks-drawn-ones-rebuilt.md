# Anniversary drawn properly (part 1 of looks-drawn-ones-rebuilt)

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
| new, speeds 10 and -10, quiet, jumping and random music, both tints | 3 | 3 |
| new, speed 1, music jumping every frame, both tints | 1 | 1 |

- Hearts crossed each other's columns, so a place could be passed four times a second. Now four
  hearts in one lane take at least 1.13 s to pass a place at speed 10 (asserted).
- The beat made each heart wider and narrower eleven times a second at speed 10. It now only
  stretches upwards, slower than the slowest heart rises (0.068 against 0.09), so no edge turns back.
- The music dims a look's tint by up to three tenths before the look sees it. The fill's light now
  grows by equal steps as the tint's light doubles, so that dip is at most 0.089 of full light.

**It is dimmer.** The fill at its own tint gives 0.22 of full light; the middle of an old heart gave
0.30. White gives 0.35, was 1.0. A tint under 0.11 of full light is drawn as it was. Over the whole
picture, at its own tint and averaged over 40 s, it gives about 72 % of the light it did. Any fill
over about 0.18 that follows the tint in step flashes with the music, so some of this cannot be avoided.

## Tests written

`cargo nextest run -p lumap-sources generator::looks::hearts`:

- `the_rise_count_sees_a_flash_and_not_a_flicker`
- `no_place_brightens_more_than_three_times_a_second_at_any_speed_with_any_music`
- `dragging_the_tint_from_black_to_white_while_it_runs_does_not_flash`
- `a_fourth_heart_never_comes_within_a_second_and_the_beat_never_turns_an_edge_back`
- `the_music_is_never_a_tenth_of_full_light_whatever_the_tint`
- `every_heart_has_two_round_lobes_and_one_point_on_a_door_a_square_and_a_shelf`
- `a_heart_is_the_colour_it_is_tinted_and_never_white`
- `they_all_beat_together_and_rise`

The tests that go over every look, by reading (`cargo nextest run -p lumap-sources generator::`):

- `flash_tests.rs`: at most three passes a second at speed 10, and no music there. No rate in
  `flashing.rs`, as before, and it needs none.
- `wall_tests.rs`, `water_fire_and_sky_are_black_where_nothing_burns_or_shines`: unchanged. It wants
  over half the picture black (the copy says 0.77 to 0.81) and a red of 255 under a white tint: the
  glint gives it (255, 217, 230 at the most).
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
- `render_look_previews`: look at `docs/images/looks/hearts.png`, and copy it to the site.
- The Library's tile: do they read as hearts that small?
- On a door, a square and a shelf: whole hearts, none stretched, none touching.
- Speed 0.2, 1 and 10; tints rose, white, blue, gold; "Move with the music" on.
- `generator_costs` in release, before and after: not measured.

## To check on the real rig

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
- Three rises a second at speed 10 is the limit itself. It rests on the 1.13 s above.
- The glint is counted safe for a tint with one part at full, which the look's own has. With a duller
  tint (0.8 grey) and music jumping every frame the glint itself, one or two pixels in a heart, rose
  five times a second in the copy; a place never did more than three.
- Laid over another lit picture (it comes with "Screen") the sum is not bounded here.
- The colours of a tint shift slightly: light is scaled, not the stored value.
- The rise tests draw 1620 small pictures in an unoptimised build: seconds, by guess.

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
