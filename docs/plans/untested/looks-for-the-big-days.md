# Eyes in the dark (a new look)

Written 2026-12-22 by reading. **Not built, not run.** A throwaway C copy of the drawing gave the
pictures that were looked at and the counts below: a model of the code, not the code.

The to-do named six looks. This is the Halloween one. The rest are tasks of their own (see "Left on the to-do").

## Files changed

- `crates/lumap-sources/src/generator/library/eyes_in_the_dark.rs` (new): the drawing.
- `crates/lumap-sources/src/generator/library/eyes_in_the_dark_tests.rs` (new): its tests.
- `crates/lumap-sources/src/generator/library/mod.rs`: the `mod` line and the arm in `render`.
- `crates/lumap-core/src/project/source_types.rs`: `GeneratorKind::EyesInTheDark`.
- `crates/lumap-core/src/project/generators.rs`: `ALL` (64), category Seasonal, label.
- `crates/lumap-core/src/looks.rs`: one `Look`, at the end of the Seasonal group.
- `crates/lumap-core/src/looks/occasions.rs`: in the halloween list, third. Not first: the session's
  `an_occasion_with_no_theme_gets_looks_that_suit_it` pins which look a halloween design starts with.
- Tests that pin the above: `looks_tests.rs` (60), `project/tests.rs` (64, and the list of
  Seasonal kinds), `looks/occasions_tests.rs` (halloween finds it).
- `crates/lumap-app/src/editor/ui_tests/looks_tests.rs`: one new test.
- `todo/`: the split.

No `SCHEMA_VERSION` bump: a kind is saved by its name in snake case (`eyes_in_the_dark`) and no older
file has it. No dial, no hour, no arm in `project/flashing.rs`.

### Frost crystal is not in this change

It was, and the lead took it out: `looks-use-timed-and-relief` moves the crystal to `seasonal/frost.rs`
and cures it more thoroughly, and two rewrites of one function cannot both land. What was found here,
and is why it must be cured there: with a white tint, music on and a pulse that jumps between nothing
and full on every picture, a 64th of the picture rose by a tenth 15 times a second at speed 1 (14 at 3,
11 at 10), and its lines were pure white. A beat made it 40 % brighter at a step.

"Sky lanterns" was counted the same way and left alone: 1 rise a second at most in a 64th and 2 in a
256th, at speeds 1, 3 and 10, with any music, and no pixel of it is pure white by its own colours.
Single pixels in a flame reach 5 at speed 1 (0.1 % of the picture).

### The four safety checks for Eyes in the dark

1. **Rises.** A pair follows a fixed list of moments: open (0 to 1.2 s), look aside (4 to 12.5), blink
   (17 to 17.75), look the other way (21 to 30.5), close (34.5 to 36), then nobody for 36 s. Colour is
   fixed to the eye and only the pupil and lids move, so a point can brighten on opening, twice as a
   narrow pupil passes over it and back, and on the blink: spaced so that no ten seconds hold
   more than two, forwards or backwards, which is one second at speed 10. The counts are under
   "Second reading". Music takes 4 % of level between beats, 0.07 of full light at most.
2. **White.** No part is white: the glints are 0.9, 0.88, 0.8 and cover under 0.1 % of the picture.
3. **Easing.** Lids take over a second. A pair moves to another spot only while nobody is there, so there
   is no seam. Some eyes are open at 0 s, as with every look that has no beginning.
4. **Tests that loop over every look**, and why this one should pass:
   - `flash_tests.rs`: see 1; `wall_tests.rs`: square native size, and at 12 s and 20 s only lids and
     pupils move, a hundredth of the picture.
   - `generator/mod.rs`: at 32 by 32 the picture differs between 1.25 and 2.3 s (a pair is
     opening); quiet music draws the same picture; tint and alpha go through `Canvas::paint`; any size.
   - `no_generator_costs_many_times_what_the_others_do`: a few small shapes, each drawn only into the
     pixels round it, then one multiply a pixel. Not measured.
   - `generator/looks.rs` and `illusions.rs` count the library already.
   - `parity_all_content.rs`: about 2 % of the picture is lit at the first moment.
   - `looks_tests.rs`, `occasions_tests.rs`, `project/tests.rs`, `dial_tests.rs`: unique name, has a
     look, label is its name, not in the music list, no dial.

## Tests written

`cargo nextest run -p lumap-sources generator::library::eyes_in_the_dark`:

- `every_eye_is_whole_and_clear_of_its_neighbours_on_any_shape` (1:2, 1:1, 4:1)
- `an_owls_eye_is_as_wide_as_it_is_tall_on_a_door_a_square_and_a_shelf`
- `a_pair_comes_and_goes_gently_blinks_once_and_looks_both_ways`
- `nobody_opens_their_eyes_in_the_same_spot_twice_running`
- `no_point_of_it_brightens_more_than_twice_a_second_at_any_speed_or_to_any_music`
- `dragging_the_speed_from_end_to_end_is_no_flash`
- `it_is_eyes_on_black_and_nothing_in_it_is_white`
- `music_only_ever_dims_it_and_a_beat_is_its_own_light`

`cargo nextest run -p lumap-app a_search_for_halloween_finds_the_eyes_and_one_undo_takes_them_off_again`

Also: `cargo nextest run -p lumap-core`, `cargo nextest run -p lumap-sources generator`,
`cargo nextest run -p lumap-render`, `cargo nextest run -p lumap-session an_occasion`. The cost:
`cargo test --release -p lumap-sources -- --ignored --nocapture generator_costs`.

## To check by hand in the app

- Library, search "halloween": the tile "Eyes in the dark"; on a door, a square and a shelf.
- At 96 pixels (the tile) an eye is about 3 pixels in radius: does it still read as eyes?
- No golden, example or picture in `docs/images` shows this look.

## To check on the real rig

- From 3 m, on a dark door: are the smallest eyes (about a twenty-fifth of the door's width) seen?
- Is it friendly enough for a house with children? It is meant to be odd, not frightening.

## Least sure of

- The counts and pictures are from the copy, which leaves out the dither (under one step of 255).
- A big green eye wholly inside one 64th of a 16:9 picture gives 0.10 of full light, so that place rises
  by a tenth once as the eye opens. It is one of the two rises above, not a new one.
- `SORTS` is a `static` so that `&SORTS[i]` lives long enough. `of` in the tests takes a plain `fn`
  that closures without captures become.
- Clippy: the closure in `eye` has many short names (allowed in the workspace's lints).
- The UI test clicks the tile while a search is typed, and then "Undo", as neighbours do one at a time.
- Two pairs of the same sort can stand next to each other.

### What the to-do said that is not so

- "The holiday looks" are not in `seasonal.rs`: it has cherry blossom, lanterns and the frost crystal. The
  three Christmas looks are only on the owner's PC, so nothing of theirs could be changed.
- "A door that opens onto somewhere else" and "a hand on the glass" are written already (look-the-lift,
  look-unzipped, look-hand-in-the-door), and New Year rockets are in look-midnight-over-the-shelf, though not
  on the beat.
- "the count 59 looks (62 with the three)": other looks are being merged, so the lane sets it.
- The notes file `library-audit-looks-2026-12-21.md` is not in the repository.

## Left on the to-do

- The proof: build, tests, the cost, the sheet from `render_look_previews`, the docs and counts.
- Split off: `looks-christmas-three` (waits on the owner, D13), `look-fireworks-on-the-bar`,
  `look-birthday-with-a-name` (after `looks-short-text`), `look-bookshelf-that-hides-a-room`.

## Line for the looks page

**Eyes in the dark**: pairs of eyes that open slowly in the black, look about and close again. For
Halloween, on a door, a hedge or a dark corner; nothing jumps out.

## Lines the lane must add

- `docs/terms.json`: `{"name": "Eyes in the dark", "also": [], "how": "N", "goes_to": "design/looks.md#edges-walls-nature-and-the-rest", "group": "Looks", "says": "A look. Pairs of eyes that open slowly in the black, look about and close again. For Halloween, on a door, a hedge or a dark corner."},`
- `docs/design/looks.md`: Seasonal is 4; its row in the table. `docs/design/media.md`: "eyes in the dark" after
  "frost crystal", one generator more.
- `CHANGELOG.md`: "New look: Eyes in the dark."
- `docs/reference/whats-new/0-16.md`, under 0.16.1: the new look.
- The counts: one look and one generator more. No dial.

## Second reading

2026-12-22, by somebody who did not write it. **Read, not built, not run.**

What was read: every line of the diff against the definitions it uses (`canvas.rs`, `scratch.rs`,
`pulse.rs`, `phase.rs`, the generator's own tests, the occasions, the Library and its UI tests).

Changed:

- Frost crystal taken out: `seasonal.rs` is the base's again (see above).
- `eyes_in_the_dark.rs`: the moments are further apart (`ROUND` 46 to 72, `STAYS` 23 to 36, the times in
  `lids` and `gaze`). A pixel counted exactly three at speed 10, and four when the speed was swept; now two,
  and three. Constants only. A pair looks aside for eight or nine seconds, and there is one blink in 36 s.
- The tests follow: times, and the limit is two, over eight seconds (more than a whole round at 10).

A new C copy, made from the Rust: 60 pictures a second with the dither, no music, music that jumps
every picture, and random music. Most rises of a tenth of full light in any second:

| Pictures 48x96, 64x64, 128x72, 160x40 | As written | Now |
|---|---|---|
| any pixel, speed 1 / 4 | not counted | 1 / 2 |
| any pixel, speed 10 and -10 | 3 | 2 |
| any pixel, speed swept -10 to 10 and back for 30 s | 4 | 3 |
| a 64th, speed 10 and -10 | 1 on 128x72, else 0 | the same |

At the show's own sizes (181x362, 256x256, 512x128), 10 and -10: 2 for a pixel, 0 for a 64th.

1. **FLASH**: above. No place of the size `flash_tests.rs` measures passes one, and no part of it is large.
2. **WHITE**: the brightest part is the glint, 0.9, 0.88, 0.8; no pixel over 235 in all three; under 0.1 % is pale.
3. **EASING**: lids 1.2 s to open, 1.5 s to close; the spot changes only while a pair is shut; nothing jumps at
   12 s or 20 s in the copy (a mean change under 0.02 of a step).
4. **LOOPS**: `parity_all_content` needs over 20 lit pixels in its first picture: 208 at 64x36, 7 pairs open at
   0 s. At 32x32 the pictures at 1.25 and 2.3 s differ. No match over `GeneratorKind` elsewhere needs an arm, and
   no test counts "Seasonal (3)". The halloween design still starts with "Nocturnal alley", because `pick_theme`
   leaves out "Somebody's in there" and takes the next; the new look takes the second place, where the
   stairwell was. The UI test sets the search and clicks as `content_tests.rs` and its neighbours do.

It is a pure function of the time and the pulse: the spot, the size and the sort come from a hash of the place
and the round. A look at the copy's pictures: on the 96-pixel tile the pairs still read as eyes, the
cat and the owl best, the sleepy ones as blue slits. For the owner's eye.

A build is most likely to reject: a type in the tests' `of` and `worst` closures, or a pedantic lint.

Verdict: ready for the proving lane.
