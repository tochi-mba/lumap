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

## Second reading

Read whole on 2026-12-22 by someone who did not write it. Nothing was compiled or run. The look's
arithmetic was copied into a small Python program outside the repository and its pictures and
flashes counted there; that is evidence about the numbers, not a test of the Rust. Where this
section and the ones above differ, this one is right.

**Fixed**

- `library/paper_door.rs`, `draw` and `visit`: the look no longer hears the music. The pulse falls
  to nothing in the silence between two notes (`lumap-session/src/pulse.rs`, `SILENT`), so the
  tail's swing jumped from wide to narrow and back at every note. In the Python copy, five to
  eight brightenings a second beside the tail at four to six notes a second. It was a way from
  `pulse` to brightness, and the test (steady music) could not see it. With it went the argument
  in `library/mod.rs`, `audio_reactive: true` in `looks.rs` and the added name in the pinned list
  in `looks_tests.rs`, which is again as it was. The to-do keeps the wish.
- `library/paper_door.rs`, `WALK`: 0.16 is now 0.12. At 0.16 and speed 1.5 the soft edges of a far
  cat's legs left almost nothing to spare: a fourth, faint brightening (2 % of full) forwards, and
  a full fourth (5 %) in a few places backwards, which a project file can ask for. At 0.12 the
  Python copy counts three at most, both ways, at four depths. A visit comes every 24 to 39 s on a
  square.
- `library/paper_door.rs`, `KEPT_SIZES`: 4 is now 12. With five shapes up at once the sheet would have been
  worked out again for each, every frame.
- `library/paper_door_tests.rs`: any pulse draws the picture of silence; the pixel test plays notes with
  silence between them, set to speed 10; the speed test asks for a quarter to spare; the moment
  the cat stands is 9.5 s; more sizes than are kept.
- `project/flashing.rs`: the comment only. `todo/look-the-paper-door.md`: the fade-in, the dial's UI test,
  the try-out card and the music are named as left, and the dial's arm is in `render_dialled`.

**The shared flash table is still touched.** `Self::PaperDoor => 2.0` stays. A look is given a time and not
its speed, so without the arm it runs at up to ten times its pace: to be safe there the cat would
have to cross at 0.02 of the short side a second at speed 1. The tail would swing 3.5 times a
second as well. What the arm does: `safe_speed` draws the look at 1.5 at most, either way.
`GeneratorSource::new`, `configure` and a change of pattern all go through it, so the inspector
(0 to 4), OSC, MIDI, cues and the lab (`/source/<id>/speed`, 0 to 10) and a project file do too.
The inspector and `validate` also warn above 1.5. The table is defined as flashes of a quarter of the
picture and this is a strip, so 2.0 is on the careful side of that definition; for one place it is
right. Four legs take 0.26 / 0.12 = 2.2 s at speed 1 (1.85 a second), 1.44 s at speed 1.5. The
only tests that loop over the table are the ones in `flashing.rs` and `flash_tests.rs`.

**The four checks**

1. FLASH: only the cat darkens a place and lights it again. Four legs in 1.44 s at the fastest: three
   in any second at most. The tail swings 0.5 times a second there. The lamp moves 6 % in nine
   seconds (six at speed 1.5). Music reaches nothing.
2. WHITE: paper is at most 0.62 of full, the lamp's factor never over 1. The assert is at most 160
   of 255 with a white tint at four shapes; the Python copy gives 146 to 156.
3. EASING: the cat walks in and out past the frame and slows to stop, and nobody is there where one
   visit gives way to the next. The paper itself does not fade in: left on the to-do.
4. LOOPS: every test over `ALL` or `LOOKS` was read against it. The line the writer asked for in
   `generator/looks.rs` is in `crew5/base` now. `xtask`'s count of looks and kinds in the docs is the lane's.

**A build is most likely to reject:** nothing found. `cast(&self.body())` hands `&[Bone; 7]` to a closure whose
argument is written `&[Bone]`: that coerces. The lock is held while a sheet is worked out, as
`TimedLayer` in `helpers.rs` does. The tests' slowest is the pixel test (1200 pictures of 64 by 64).

**Verdict:** ready for the proving lane, with a third reader on the flash arm.

## Third reading

Read on 2026-12-22 by a third person: the flash arm and the second reader's changes. Nothing was
compiled or run. The numbers come from a new C copy of the look's arithmetic, written from the Rust
and not from the second reader's copy; it is evidence about the numbers, not a test of the Rust.
Where this section and the ones above differ, this one is right.

**What the count was.** As it stood, at speed 1.5 and -1.5 a place got three rises of a tenth of
full light in one second at depths 0.04, 0.16 and 0.28, two at 0.4 (three at -1.5 for a rise of
0.08). Not only the legs: the tail and the two ears stand at one height too. At speed 10 it was four
to seven. So the arm was needed, and there was no margin under it.

**Now it is safe by how it is drawn, and the arm is gone.** `project/flashing.rs` is as it is in
`crew5/base`: this change no longer touches it. The look runs at the speed that is set, up to 10,
and neither the inspector nor `validate` warns about it. What changed in `library/paper_door.rs`:

- The legs' shadow is pale (`LEGS`, `legs_dark`): under the belly it takes 0.17 of what the body
  takes, 0.07 of full light with a white tint, and goes over into the body's dark between 0.12 and
  0.17 over the floor. The four are cast together, so two crossing are no darker than one.
- `PAPER` 0.62 is now 0.5: less light at eye height, and a leg can be more easily seen for the same
  light taken.
- The tail's tip is at 0.3, not 0.4, so it is below the gap between the ears. It sways with the way
  walked and not with time: it only ever goes forward, and is still while the cat stands.
- The ears no longer move when the head turns (only the muzzle does), and the body no longer bobs.
- `PAUSE` 3.6 is now 8, so that the head turned away, the nose leaving and the tail do not all fall in
  one second at speed 10. `REST` 12 is now 10: a visit every 28 to 40 s on a square or a door.
- The lamp does not stir (`STIR` is gone). Its slow drift carried a half-lit place over a tenth.

In the C copy at speed 10 and -10: two at most, for a rise of 0.1 and also of 0.08. That is over
square, 16:9, 4:1 and door-tall pictures, 96 to 432 pixels on the short side of the square, near and far cats,
the tail, and one visit giving way to the next with the shortest gap. For a rise of 0.05 it is three,
and four in one to six pixels at the paws: under a tenth, so not a flash.

**Tests.** The pixel test is at the real speed, 10 and -10, and asks for two at most; the older, stricter
count (half a tenth, at speed 1.5) is kept beside it and now asks for two instead of three. The test
of the held speed went with the arm. New: the legs take 0.04 to 0.08 of full light, and the tail
only goes forward and stays under the ears' gap.

**How it appears.** Empty lit paper, at once, at half of full: one step up, with only the cue's
crossfade to soften it. **Start again:** the look has no beginning (`has_beginning` is false), so the
app shows no button. The address `/source/<id>/restart` does reach it, as every look. Sent while the
cat is on the paper it takes the cat away in one frame: one cut up, over the cat's own size. The
drawing cannot soften that, since it is told a time and nothing of what was shown before. Sent
several times a second at a high speed it could flash a strip by the edge.

**The kept sheets.** Twelve at most, the oldest dropped first; a poisoned lock is taken over; working a
sheet out asks for no other lock; a sheet hangs on its size only, so tests side by side draw the same.

**Least sure of:** whether pale legs under a black cat please a person. In the C copy's pictures of a
door it reads as a cat, near and far. `library/mod.rs`: `pulse` is used by no arm if this look is
merged alone, which `-D warnings` refuses; any other look beside it uses it.

**Verdict:** ready for the proving lane, after a look that uses `pulse`.
