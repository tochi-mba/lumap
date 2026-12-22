# The paper door

The first part only ("Split when taken", 1): the lamplit paper, its lattice and the cat. No people
yet, no dial. Written, not built or run; no picture of it has been looked at.

## Files changed

- `crates/lumap-sources/src/generator/library/paper_door.rs`: the drawing (new).
- `crates/lumap-sources/src/generator/library/paper_door_tests.rs`: its tests (new).
- `crates/lumap-sources/src/generator/library/mod.rs`: the `mod` line and the arm.
- `crates/lumap-core/src/project/source_types.rs`: `GeneratorKind::PaperDoor` (`paper_door` in a
  file). No `SCHEMA_VERSION` bump: an old file never holds the new word, and nothing else in the
  format changed. An older lumap cannot open a show that uses it, as with every new look.
- `crates/lumap-core/src/project/generators.rs`: `ALL` (64), Facade, "The paper door".
- `crates/lumap-core/src/project/flashing.rs`: a rate of 2.0, which holds the look at speed 1.5.
- `crates/lumap-core/src/looks.rs`: the look, last of Facade.
- `crates/lumap-core/src/looks_tests.rs`: the count (60) and the list of looks that move with music.
- `crates/lumap-core/src/project/tests.rs`: the count of kinds (64).
- `crates/lumap-app/src/editor/ui_tests/looks_tests.rs`: one new test.
- `todo/look-the-paper-door.md`: rewritten to what is left.

**Needed in a file this change may not touch, or a test fails.**
`the_look_generators_render_and_the_first_batch_kinds_do_not` in
`crates/lumap-sources/src/generator/looks.rs` does not know the `library` folder, so it fails for
every look in it. After its `seasonal::render` line it needs, once for all the new looks:

```rust
                .or_else(|| super::super::library::render(kind, 1.0, c, [1.0; 4], quiet))
```

Counts for the lane: `docs/design/media.md` says "63 patterns", and the look needs an entry in
`docs/terms.json` if `check-docs` asks one of every look.

## Tests written

`cargo nextest run -p lumap-sources generator::library::paper_door` runs:

- `the_paper_is_lit_well_under_white_in_a_black_lattice_at_any_shape`
- `the_same_moment_is_the_same_picture_whatever_was_drawn_between`
- `a_cat_near_the_paper_is_small_and_sharp_and_one_near_the_lamp_large_and_soft`
- `a_planted_paw_stays_where_it_is_until_it_lifts`
- `it_stops_with_every_paw_down_and_looks_at_you`
- `it_comes_in_and_leaves_out_of_sight`
- `music_swings_the_tail_and_a_beat_changes_nothing`
- `nowhere_does_it_brighten_more_than_three_times_a_second_at_any_speed`
- `the_speed_is_held_where_four_legs_take_over_a_second_to_pass`

`cargo nextest run -p lumap-app the_paper_door_goes_on_the_chosen_surface_and_one_undo_takes_it_away`

Changed tests: `cargo nextest run -p lumap-core looks project`

The four things about people in the room, by reading:

1. **Brightening.** The lamp stirs by 6 % at most over nine seconds, and the beat is not used.
   Only the cat darkens a place and lets it light again. At paw height that is four legs, and a
   paw only ever goes forward in the room, so each leg passes a place once. The fourth leg is
   clear of a place no sooner than 0.26 of walking after the first (the distance from hind to
   fore feet). At speed 1 the cat walks 0.16 a second. The existing hold in `flashing.rs` keeps
   the look at speed 1.5 or less, so 0.24 a second: never a fourth in one second. There is no
   limiter in the look.
2. **White.** The paper is at most 0.62 of full, so 158 or 159 of 255 with a white tint.
3. **Coming and going.** The cat walks in and out past the frame, and slows to stop. No loop jumps:
   nobody is in the picture where one visit gives way to the next.
4. **The tests that loop over every look**, read one by one:
   - `flash_tests.rs` (every kind at speed 10): passes by 1.
   - `wall_tests.rs`: `no_look_jumps_where_its_loop_comes_round` (12 s and 20 s): everything is
     continuous in time. `a_scene_from_a_tall_photograph_is_drawn_tall`: native size is 256 square.
   - `generator/mod.rs`: the same input is the same picture, 1.25 s and 2.3 s differ (the cat's nose
     is in and the lamp has stirred), tint and alpha are honoured by `Canvas::paint`, silence
     draws the plain picture, and any size is drawn at that size. Cost against the middle look:
     expected well under ten times, not measured.
   - `helpers_tests.rs`: it has no dial and takes no hour, so both loops draw it plainly.
   - `generator/looks.rs`: **fails** without the line above.
   - `looks_tests.rs`, `project/tests.rs`: names and counts, changed here. `dial_tests.rs`: no
     dial, so its list stands.
   - `flashing.rs` tests: held at 1.5, over the 1.2 they ask; 2.0 a second at speed 1.
   - `parity_all_content.rs`: most of the picture is lit, so it is not blank. It is a picture like
     any other to the renderer.
   - `ui_tests/looks_tests.rs` has no loop over looks; the new test is the only one that meets it.

## To check by hand in the app

- Design, Library, Looks: the tile "The paper door" shows the lattice and, half of the time, a cat
  you can tell is a cat.
- On a door-shaped surface: the cat walks like a cat, no paw slides, it stops, turns its head and
  goes on. Wait for a second and third visit: some are large and soft.
- Tick and untick "Move with the music" with a song on: the tail swings wider, nothing pulses.
- Set the speed to 3: the app says it is held, and the cat goes no faster than at 1.5.
- Look at `lumap render` pictures at door, shelf and square shapes.

## To check on the real rig

- The paper on a real door in the dark: warm, not glaring at eye height, readable from the sofa.
- The black frame round the paper hides a surface that is a little off the door's edge.
- The soft far cat still reads as a cat through a projector that is slightly out of focus.
- Frame time in a release build at 960x540: the middle, the worst and the first of 600 frames.

## Least sure of

- Whether the cat looks like a cat. Its shape was worked out on paper and never seen.
- The figures in the tests (edge widths, how much is lit, twice as large) are worked out by hand.
- The proof about the four legs is by hand too; the test that looks at every pixel is the judge.
  If it fails, raise the rate in `flashing.rs`; do not loosen the test.
- `flashing.rs` is the flash limit, a dangerous kind: its reviewer should read that line first. The
  app will say the look "would flash" when set over 1.5, though it is legs passing and only a strip
  of the picture.
- A look with a rate over 1 hears music softly (`AudioPulse::softened`), so this one asks only
  whether there is music, not how loud.
- The closure `cast` in `Cat::shadow` takes `&[Bone; N]` for `&[Bone]`: it should coerce.
- The first look at a size works the paper out under a lock; others of that look wait for it.
- A long shelf (4:1) sees a visit every 40 to 50 seconds, not 20 to 40: the way is longer.
- It does not fade in from black as the to-do asks. A look has no clock of its own that starts when
  it is put up, so a fade written into it would mostly never be seen; the paper starts empty and a
  cue's fade brings it up.

Claims in the to-do that do not hold: a dial needs an arm in `render_tuned`
(`generator/helpers.rs`) besides `GeneratorKind::dial`, which the to-do does not say; the look
count is not the only one (`project/tests.rs` counts the kinds); and `brightest` and `black_share`
are private to `wall_tests.rs`, so this look's tests have their own.

## Left on the to-do

The people, the one who comes to listen, the dial, the hand along the panel, the pages and
counts, the measured frame time and the renders. The to-do is rewritten to these.

## Line for the looks page

**The paper door**: a door of warm lamplit paper in a dark wooden lattice, with a cat that walks
past behind it, stops, looks at you and walks on.
