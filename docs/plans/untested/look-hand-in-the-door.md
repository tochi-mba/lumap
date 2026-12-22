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
- `crates/lumap-core/src/project/flashing.rs`: no rate; `fewest_beats_per_cycle` is 8 for the kind (why: below).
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
   its round, and `/source/<id>/beats_per_cycle` goes down to 0.25: `fewest_beats_per_cycle`
   is 8 for this look, so a held round is never shorter than two bars (see "Second reading").
2. **White.** The door is at 0.5 and `relief` never gives over 1.28 times flat, so 0.64 is the top.
   Asserted (at most 164 of 255, mean 120 to 130) with and without music.
3. **Eased.** `out` starts and ends at nothing with no slope; the door is one flat picture where the
   round comes round. Asserted frame by frame.
4. **The tests that loop over every look**, read one by one:
   - `looks_tests.rs`: unique name, a look for the kind, label equal to the name, count 60. It does
     not move with the music as it comes, so the list of party looks is unchanged.
   - `project/tests.rs`: 64 kinds, unique labels. `dial_tests.rs`: no dial, no beginning, no hour.
   - `flashing.rs`: no rate, so never held by speed; its 64 beats are over the fewest, 8.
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
  small steps, about 0.15 s in the second reader's C copy at `-O2`, on the drawing thread. Other
  threads that want it wait. Never measured.
- **`no_generator_costs_many_times_what_the_others_do`.** Each frame of a press samples and shades
  a 160 by 160 square on one thread before the picture. It should be near an ordinary look; not measured.
- **The thresholds** (how far the cloth stands out, how many pixels are touched, 8 of 255 a frame)
  come from the Python copy with some room left.
- **`flashing.rs` is outside the brief's list of files to touch.** It is there because `cycle`
  without a fewest number of beats would let an address ask for a round of a quarter of a beat.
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

## Second reading

Read 2026-12-22 by an agent who did not write it. **Not built or run.** The arithmetic was copied
into a throwaway C program (same row-by-row settling as the Rust); the numbers below are the copy's.

**Changed**

- `project/flashing.rs`: the rate of 0.3 is gone. That table says how often a quarter of the picture
  flashes, and 0.3 was not true: at speed 10 it said three a second, and the copy counts one.
  What it was there for, a shortest round for a song, is now said directly:
  `fewest_beats_per_cycle` is 8 for this look, with two asserts beside the ones for the other looks.
- `hand_in_the_door_tests.rs`: rises are also counted backwards (speed -10) and with music that
  jumps from nothing to all of it at every frame.
- `hand_in_the_door.rs`: two comments (the cost of the cloth, the eight beats).

**Why a hold on the beats is still needed.** The look is safe by drawing at every speed: a press is
one rise of a tenth a place, whatever hurries it. But a look is told only its phase, so it cannot
tell a round of a quarter of a beat from one of 64. `SongLock` alone allows three rounds a second
(as fast as speed 90), where the copy found places with 4 rises in a second. With eight beats a
round it finds 1 at 240 beats a minute, 2 at 480 and 3 at 1000. The other looks with a `cycle`
either flash once a round, which `SongLock`'s three a second covers, or have a true rate (Scan).

**The four checks**

1. **Flash.** Rises of a tenth of full light in any one second, at any pixel, square and door: 1 at
   speeds 1, 4, 7, 10 and -10. Rises of a twentieth: at most 2. Hostile music (any value, any frame)
   at speed 10 or -10: at most 2, and none while the hand rests; all of the music moves no place by
   more than 0.009. Sliding onto a song's beat from anywhere in the round: at most 2.
2. **White.** `relief` gives at most 1.276, so 0.638 of full; the copy's brightest is 163 of 255.
   The mean stays between 125 and 128. Asserted.
3. **Easing.** A press is eased both ways (at most 4 of 255 a frame at speed 1) and the round comes
   round on a flat door. The door itself has no fade of its own: it is there at half of full light
   the moment it is shown, once, and the cue's fade is what eases that, as for every look without a
   beginning. **Start again**, a scrub or a song that jumps in the middle of a press does cut from the hand to
   the flat door: one rise, in the hand's dark parts only, once for each time somebody does it.
   Something that sent `/source/<id>/restart` four times a second or more at a high speed would
   make those parts flash; that is so of every look and is not new here.
4. **Loops.** `ALL` (64), the enum (64) and `LOOKS` (60) were counted and agree with the pinned
   numbers. No test pins how many looks Edges has. The first frame is an even door, so far more than
   20 pixels are lit. Nothing is read from the camera or from vision.

**Compiler doubts, settled by reading.** `sample(&kept, ..)` is a function argument of type `&[T]`,
where `&Arc<Vec<f64>>` derefs through `Vec` to `[f64]`. `size` is private to `generator`, and the
tests are a descendant of it. `many_single_char_names` and the cast lints are allowed in `Cargo.toml`.

**Cost.** A frame of a press is about 1.2 ms on one core in the copy, of which 0.7 ms is the square
of cloth. Against a limit of ten times the middle look that is no risk, and the cloth is not in it
(best of five). The cloth is kept in a `static` `OnceLock`: the same for every size, one copy of
17 levels (1.7 MB), safe for tests side by side, no `unwrap`.

**Most likely to fail in a build:** the counted thresholds in the tests, all of which the copy
passes with room; nothing else stood out.

**Left to look at.** The cloth took about 0.15 s in the copy, not a few hundredths: a stutter, once
in the life of the program, as the first press starts, and it may be in the middle of a show. Measure
that frame in release; if it shows, work the cloth out on a thread while the door is still flat.

Verdict: `ready for the proving lane`.
