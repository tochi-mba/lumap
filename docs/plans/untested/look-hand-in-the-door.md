# look-hand-in-the-door

Written 2026-12-22, **not built or run**. One hand, the look running by itself. The other hands,
the cat's paws and the dial stay on the to-do; the whole wall is the new to-do `soft-wall`.

The shape of the hand, the timing and the numbers in the tests were tuned on a Python copy of the
same arithmetic, whose pictures were looked at. The Python is not the Rust: its cloth is settled in
a different order (red and black points by turns, not row by row), and nothing here was compiled.

## Files changed

- `crates/lumap-sources/src/generator/library/hand_in_the_door.rs` (new): the drawing.
- `crates/lumap-sources/src/generator/library/hand_in_the_door_tests.rs` (new): its tests.
- `crates/lumap-sources/src/generator/library/mod.rs`: the `mod` line and one arm in `render`.
- `crates/lumap-core/src/project/source_types.rs`: `GeneratorKind::HandInTheDoor`.
- `crates/lumap-core/src/project/generators.rs`: `ALL` (64), category Edges, label, and `cycle`.
- `crates/lumap-core/src/project/flashing.rs`: a rate of 0.3 for the kind (why: below).
- `crates/lumap-core/src/looks.rs`: the `Look`, at the end of the Edges group, and its colour.
- `crates/lumap-core/src/looks_tests.rs` (60 looks), `crates/lumap-core/src/project/tests.rs` (64 kinds).
- `crates/lumap-app/src/editor/ui_tests/looks_tests.rs`: one new test.
- `todo/look-hand-in-the-door.md` (rewritten to what is left), `todo/soft-wall.md` (new).

No `SCHEMA_VERSION` bump: the kind is saved by its snake-case name, `hand_in_the_door`, which no
old file contains. An older lumap cannot read a show that uses it, as with every new look.

### The four safety points

1. **Rises.** A press is one eased push and one eased drawing back, a fifth of a 30 s round. In the
   Python copy no pixel rose more than twice in any second at speeds 1, 2, 4, 7 and 10. A beat
   changes nothing; the slow body of the sound (`bass`) deepens the relief by a tenth at most,
   which moved no pixel by more than 0.011 of full light. The look has a `cycle`, so a song can hold
   its round, and `/source/<id>/beats_per_cycle` goes down to 0.25: the rate in `flashing.rs` makes
   `fewest_beats_per_cycle` 9, so a held round is never shorter than nine beats. That rate also
   puts `fastest_safe_speed` at 10, which is the fastest anyway.
2. **White.** The door is at 0.5 and `relief` never gives over 1.28 times flat, so 0.64 is the top.
   Asserted (at most 164 of 255, mean 120 to 130) with and without music.
3. **Eased.** `out` starts and ends at nothing with no slope; the door is one flat picture where the
   round comes round. Asserted frame by frame.
4. **The tests that loop over every look**, read one by one:
   - `looks_tests.rs`: unique name, a look for the kind, label equal to the name, count 60. It does
     not move with the music as it comes, so the list of party looks is unchanged.
   - `project/tests.rs`: 64 kinds, unique labels. `dial_tests.rs`: no dial, no beginning, no hour.
   - `flashing.rs`: 0.3 is under the limit at every speed; its 64 beats are over the fewest, 9.
   - `flash_tests.rs`: at speed 10 a press comes every 3 s; at most two rises in a second.
   - `wall_tests.rs`: 12 s and 20 s are between presses, so the pictures are equal. It draws square.
   - `generator/mod.rs`: 1.25 s and 2.3 s are both in the first press and differ; the tint and alpha
     go through `Canvas::shade`; the shape is the canvas's. Cost: see "Least sure of".
   - `helpers_tests.rs`: no dial, so it is what `render_live` draws. `generator/looks.rs`: drawn by `library`.
   - `parity_all_content.rs`: drawn at time 0 or soon after, an even door, which is not blank.

## Tests written

`cargo nextest run -p lumap-sources generator::library::hand_in_the_door`:

- `the_door_is_perfectly_even_before_and_after_a_press`
- `the_fingertips_show_first_then_the_palm_and_then_it_is_gone`
- `a_press_is_eased_and_the_palm_is_fullest_half_way`
- `it_is_never_white_and_a_press_hardly_changes_the_light`
- `no_place_brightens_more_than_three_times_a_second_at_any_speed_or_song`
- `the_palm_lands_on_the_beat_of_a_song_that_holds_it`
- `a_beat_moves_nothing_and_full_music_presses_a_little_deeper`
- `every_press_is_in_another_place_and_the_whole_hand_stays_on_the_door`
- `it_draws_the_same_twice_at_any_shape_in_its_tint`

`cargo nextest run -p lumap-app hand_in_the_door_goes_on_the_chosen_surface`:

- `hand_in_the_door_goes_on_the_chosen_surface_and_one_undo_takes_it_away`

Then the tests that loop over every look: `cargo nextest run -p lumap-core looks project` and
`cargo nextest run -p lumap-sources generator`, and `cargo nextest run -p lumap-render --test parity_all_content`.

## To check by hand in the app

- Library, Looks, Edges: press *Hand in the door* on a tall surface. Within a second five dents
  show, then the palm; about seven seconds in the door is even again. The next press is at 30 s.
- Does it look like a hand, not a glove? The two creases between the bones of the palm are the
  likeliest thing to dislike (`HAND`).
- The tile: it shows the even door for four fifths of the time.
- Settings: *Move with the music*, and *Keep the song's beat* with a song the show maker listened to.
- `lumap render` at a door, a shelf and a square shape, 4 s in.
- Release timings at 960x540: 600 frames, the median, the worst, and the first frame by itself.

## To check on the real rig

- On a flat door: is the door's light even and comfortable to walk past, and does the hand read
  from across the room and from the side?
- On a door with panels: is it still worth having, or should the blurb be firmer?
- Does it frighten anybody who did not expect it?

## Least sure of

- **The first frame.** The cloth is worked out on the first press's first frame: about 12 million
  small steps, a guess of a few hundredths of a second in release, on the drawing thread. Other
  threads that want it wait. Never measured.
- **`no_generator_costs_many_times_what_the_others_do`.** Each frame of a press samples and shades
  a 160 by 160 square on one thread before the picture. It should be near an ordinary look; not measured.
- **The thresholds** (how far the cloth stands out, how many pixels are touched, 8 of 255 a frame)
  come from the Python copy with some room left.
- **`flashing.rs` is outside the brief's list of files to touch.** It is there because `cycle`
  without a rate would let an address ask for a round of a quarter of a beat.
- **The two switches.** The to-do says that with music a press lands on the beat. A look is told
  only the pulse, not where the song is, so that is done by *Keep the song's beat* and not by
  *Move with the music*.
- **Compiler doubts:** `sample(&kept, ..)` through an `Arc<Vec<f64>>` to `&[T]`; the tests read the
  private field `size` of `GeneratorSource`.
- `relief` carries an `allow(dead_code)` for looks "waiting on it"; this look now uses it, and the
  attribute is left alone because `helpers.rs` is not mine to edit.
- On a square surface the hand has little room: presses land only a few hundredths apart.

## Left on the to-do

The dial (two hands, cat's paws), two more poses, a tile that shows the hand, and whether two music
switches are clear. The strip of five renders is asserted by numbers, not saved as pictures.

Claims in the to-do that were wrong or loose: `come_and_go` was not needed; the relief shading that
suits a look is `relief` in `generator/helpers.rs`, not only the one in `topography.rs`; the tile's
picture does not show "the palm pressed half out" but whatever the clock says.

## Line for the looks page

**Hand in the door**: an evenly lit door goes soft like stretched cloth, and every half minute a
hand presses out from the other side, fingertips first.

## Lines the lane must add

- Glossary (`docs/terms.json`): "Hand in the door", group Looks: "A look for a flat door or a tall
  panel. The door goes soft like cloth and a hand presses out from the other side, then draws back."
- No dial label.
- The number of looks and of generator kinds goes up by one wherever README, docs and site say it.
- `CHANGELOG.md`: "New look: Hand in the door".
