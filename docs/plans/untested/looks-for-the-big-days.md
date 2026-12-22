# Eyes in the dark (a new look), and a frost crystal that cannot flash

Written 2026-12-22 by reading. **Not built, not run.** A throwaway C copy of both drawings gave the
pictures that were looked at and the counts below: a model of the code, not the code.

The to-do named six looks. This is the Halloween one, and a safety fix to the look the Library
offers for Christmas and winter today. The rest are tasks of their own (see "Left on the to-do").

## Files changed

- `crates/lumap-sources/src/generator/library/eyes_in_the_dark.rs` (new): the drawing.
- `crates/lumap-sources/src/generator/library/eyes_in_the_dark_tests.rs` (new): its tests.
- `crates/lumap-sources/src/generator/library/mod.rs`: the `mod` line and the arm in `render`.
- `crates/lumap-sources/src/generator/seasonal.rs`: `frost` only, its two constants and one test.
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

### What was wrong with Frost crystal, and what changed

Counted in the copy, 30 pictures a second, white tint, music on, with a pulse that jumps between
nothing and full on every picture:

| Place | Before, speed 1 / 3 / 10 | After, speed 1 / 3 / 10 |
|---|---|---|
| a 64th of the picture | 15 / 14 / 11 rises a second | 1 / 1 / 2 |
| a 256th | 15 / 15 / 14 | 1 / 2 / 3 |

- A beat made it 40 % brighter at a step and a bar made its lines wider. Now both only add 3.5 % of level,
  0.07 of full light at most, and the width stays put.
- Its lines were pure white with a white tint. They are held at 0.92: a white line gives 0.83 of full
  light where it gave 1. In its own icy tint too it is that much dimmer on the lines; the rest is as it was.
- Its glints passed 4.3 times a second at speed 10. They pass 2.9 times now (1.8 radians a second, was 2.7).

"Sky lanterns" was counted the same way and left alone: 1 rise a second at most in a 64th and 2 in a
256th, at speeds 1, 3 and 10, with any music, and no pixel of it is pure white by its own colours.
Single pixels in a flame reach 5 at speed 1 (0.1 % of the picture).

### The four safety checks for Eyes in the dark

1. **Rises.** A pair follows a fixed list of moments: open (0 to 1.2 s), look aside (4 to 6.5), blink (11 to
   11.75), look the other way (13 to 16.5), close (21.5 to 23), then nobody for 23 s. Colour is
   fixed to the eye and only the pupil and lids move, so a point can brighten on opening, twice as a
   narrow pupil passes over it and back, and on the blink: spaced so that no ten seconds hold
   more than three, forwards or backwards, which is one second at speed 10. In the copy: 3 at most at any
   single pixel at 10 and -10, seven sizes, hostile music; no 64th ever rose by a tenth. The speed swept
   end to end and back again and again gave one shelf-shaped picture 4 at single pixels, and still
   none in a 64th. Music takes 4 % of level between beats, 0.07 of full light at most.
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
   Frost crystal is in the same loops and changes only as said above.

## Tests written

`cargo nextest run -p lumap-sources generator::library::eyes_in_the_dark`:

- `every_eye_is_whole_and_clear_of_its_neighbours_on_any_shape` (1:2, 1:1, 4:1)
- `an_owls_eye_is_as_wide_as_it_is_tall_on_a_door_a_square_and_a_shelf`
- `a_pair_comes_and_goes_gently_blinks_once_and_looks_both_ways`
- `nobody_opens_their_eyes_in_the_same_spot_twice_running`
- `no_point_of_it_brightens_more_than_three_times_a_second_at_any_speed_or_to_any_music`
- `dragging_the_speed_from_end_to_end_is_no_flash`
- `it_is_eyes_on_black_and_nothing_in_it_is_white`
- `music_only_ever_dims_it_and_a_beat_is_its_own_light`

`cargo nextest run -p lumap-sources generator::seasonal`: the new
`no_music_makes_the_frost_crystal_flash_and_no_line_of_it_is_pure_white`, and the three there.

`cargo nextest run -p lumap-app a_search_for_halloween_finds_the_eyes_and_one_undo_takes_them_off_again`

Also: `cargo nextest run -p lumap-core`, `cargo nextest run -p lumap-sources generator`,
`cargo nextest run -p lumap-render`, `cargo nextest run -p lumap-session an_occasion`. The cost:
`cargo test --release -p lumap-sources -- --ignored --nocapture generator_costs`.

## To check by hand in the app

- Library, search "halloween": the tile "Eyes in the dark"; on a door, a square and a shelf.
- At 96 pixels (the tile) an eye is about 3 pixels in radius: does it still read as eyes?
- Frost crystal with "Move with the music" on: a gentle glow on the beat, nothing more.
- **Goldens and pinned pictures:** no golden case, render test, example or demo uses Frost crystal
  (grep of `tests/golden/cases`, `crates/lumap-render/tests`, `examples`, `docs/images`). It has no
  still in `docs/images/looks` either. Its own three tests in `seasonal.rs` should pass unchanged.
- The ambient atmosphere that uses Frost crystal in winter now shows the calmer one.

## To check on the real rig

- From 3 m, on a dark door: are the smallest eyes (about a twenty-fifth of the door's width) seen?
- Is it friendly enough for a house with children? It is meant to be odd, not frightening.
- Frost crystal: is it still bright enough on a window?

## Least sure of

- The counts and pictures are from the copy, which leaves out the dither (under one step of 255).
- The pixel count is right at its limit of three. A 64th of the picture is far under.
- A big green eye wholly inside one 64th of a square picture gives up to 0.09 of full light; another
  place in its round could pass a tenth. That is then one of the three rises above, not a new one.
- `SORTS` is a `static` so that `&SORTS[i]` lives long enough. `of` in the tests takes a plain `fn`
  that closures without captures become.
- Clippy: the closure in `eye` has many short names (allowed in the workspace's lints).
- The UI test clicks the tile while a search is typed, and then "Undo", as neighbours do one at a time.
- Another writer is in `seasonal.rs` for the petals: the two changes do not touch the same lines.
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
- Frost crystal's thin branches still sweep over single pixels as it grows, up to ten times a second at
  speed 10. Its light in any 256th stays within three. A crystal uncovered from the middle
  out, not scaled, would end that; it would be another picture.

## Line for the looks page

**Eyes in the dark**: pairs of eyes that open slowly in the black, look about and close again. For
Halloween, on a door, a hedge or a dark corner; nothing jumps out.

## Lines the lane must add

- `docs/terms.json`: `{"name": "Eyes in the dark", "also": [], "how": "N", "goes_to": "design/looks.md#edges-walls-nature-and-the-rest", "group": "Looks", "says": "A look. Pairs of eyes that open slowly in the black, look about and close again. For Halloween, on a door, a hedge or a dark corner."},`
- `docs/design/looks.md`: Seasonal is 4; its row in the table. `docs/design/media.md`: "eyes in the dark" after
  "frost crystal", one generator more.
- `CHANGELOG.md`: "New look: Eyes in the dark." and "Frost crystal no longer flashes with the music, and its
  lines are a little softer; old shows show the new one."
- The counts: one look and one generator more. No dial.
