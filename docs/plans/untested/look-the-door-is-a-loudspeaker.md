# The door is a loudspeaker: written, not built or run

A new look in the Party group (`GeneratorKind::LoudspeakerDoor`, `loudspeaker_door` in a file).
No cargo command was run and no picture of it has been looked at.

## Files changed

- `crates/lumap-sources/src/generator/library/loudspeaker_door.rs` (new): the drawing.
- `crates/lumap-sources/src/generator/library/loudspeaker_door_tests.rs` (new): its tests.
- `crates/lumap-sources/src/generator/library/mod.rs`: the `mod` line and the arm.
- `crates/lumap-core/src/project/source_types.rs`: the variant. No `SCHEMA_VERSION` bump: the
  kind is written as a snake-case name, and no older file can hold this one.
- `crates/lumap-core/src/project/generators.rs`: `ALL` (64), category, label.
- `crates/lumap-core/src/looks.rs`: the `Look`, at the end of the Party looks.
- `crates/lumap-core/src/looks_tests.rs`: 60 looks, and its name in the list of looks that move
  with the music.
- `crates/lumap-core/src/project/tests.rs`: 64 kinds.
- `crates/lumap-app/src/editor/ui_tests/looks_tests.rs`: one new test.

No `match` on `GeneratorKind` without a `_` arm was found outside `generators.rs`.

## Tests written

`cargo nextest run -p lumap-sources generator::library::loudspeaker_door` runs:

- `the_shape_of_the_place_picks_the_cabinet`: three, two or one speaker, inside the picture, apart.
- `a_thump_moves_the_light_of_a_cone_and_does_not_change_how_much_there_is`: the to-do's own
  test. Under 5 % between rest and full push, in bytes and in light, for every cone of all three
  cabinets, while over a quarter of the cone's pixels change.
- `the_dome_comes_out_with_the_bass_as_far_as_the_cones_are_let`: the crease round the dome moves
  outwards, less at the travel it comes with, not at all at none.
- `no_place_changes_by_a_tenth_of_full_light_whatever_the_music_does`: the flash proof, below.
- `it_is_never_white_and_black_round_the_speakers`: nothing over 200 of 255, over 30 % true black,
  the outermost pixels black.
- `it_draws_at_any_size_and_the_same_picture_for_the_same_music`: 960x540 down to 2x2.
- `the_ribbons_hang_in_silence_and_blow_outwards_on_a_beat`
- `in_silence_one_cone_gives_one_small_eased_jump_every_few_minutes`
- `silence_is_a_lamp_and_cones_at_rest_never_black`

`cargo nextest run -p lumap-app the_door_is_a_loudspeaker_goes_on_the_chosen_surface`: a press on
the tile puts it on the chosen surface, moving with the music, and one undo takes it away.

Changed: `cargo nextest run -p lumap-core looks project::tests`.

### The four things about people

1. **Brightness rising more than three times a second.** The rule in `flash_tests.rs` counts a
   change of a tenth of full light or more. What the music moves never changes any one place by
   that much: a cone stays within 0.26 to 0.43 in brightness (about 0.05 to 0.14 of full light),
   and a ribbon is 0.09 of full light on black. So no tempo or level can make a flash, and the
   test checks each pixel over the range of the pulse. Over 180 beats
   a minute the pulse itself answers every other beat (see "Second reading"). Without music, at speed 10, the lamp
   brightens 1.25 times a second and a swaying ribbon passes a place at most 2.3 times.
2. **White.** The brightest thing is the copper ring, 0.75 in red by the numbers in the code.
3. **Easing.** Nothing appears or leaves inside the look. The jump in silence rises over 0.15 s
   and falls over 0.75 s. The sway and the lamp are plain sines, so there is no seam. A beat
   swells out over 0.1 s and is back at rest 0.3 s after it (`swell`). **The look has no
   fade-in of its own**: see "Least sure of".
4. **The tests that go over every look.**
   - `looks_tests.rs`: unique name, has a look, label is the look's name, plain source id, counts.
     It has no `cycle`, so no beats per cycle.
   - `dial_tests.rs`: its dial is the fourth in the list.
   - `project/tests.rs`: unique label, count.
   - `flashing.rs`: no rate of its own, so it is held at speed 10 only.
   - `flash_tests.rs`: drawn at speed 10 without music only the lamp and the ribbons move.
   - `wall_tests.rs`: no jump at 12 and 20 s (the first jump in silence is after 37 s); native
     size 256x256.
   - `generator/mod.rs`: same picture twice; 1.25 s and 2.3 s differ by the lamp and the ribbons
     even at 32x32; tint and alpha go through `Canvas::paint`; quiet is the plain picture; drawn
     at the shape asked for.
   - `helpers_tests.rs`: told nothing, it is `render_live`.
   - `parity_all_content.rs`: lit from the first frame, so not blank.
   - the app's `looks_tests.rs`: its new test.

## To check by hand in the app

- Library, Looks, Party: the tile reads as a speaker at 96 px, and has the music badge.
- On a door, a shelf front and a square: three, two and one speaker, round, whole.
- With a song: the big cone moves with the bass and the beat, the small ones less, the ribbons lift. Without:
  a lamp, and a small jump every two and a half minutes or so.
- Does the pushed cone look pushed out, or only differently lit? That is the whole look.
- Frame time in a release build at 960x540.

## To check on the real rig

- The cones are dim on purpose (at most about 0.14 of full light). Are they bright enough on a
  real door, and does the shading still read as depth from the side of the room?
- The ribbons against the black gaps: seen at all?

## Least sure of

- How it looks. Every number (depth of shading, sizes, ridges, colours) was chosen on paper.
- The to-do says it "fades in at rest". It does not: a look's clock is the show's, not the time
  since the look was put up, so a fade at 0 would not be seen mid-show, and it would make the
  first frame blank. Fading in belongs to the cue.
- The jump in silence is every 150 s of the look's own clock, so more often at a higher speed.
- Lines a compiler or clippy may dislike: the two `&dyn Fn` casts in the first long test;
  the `match` in `library/mod.rs`, one arm and `_`, may draw a clippy remark until other looks
  are merged.
- `inside` in the tests looks at every pixel for every cone: slow in a debug build, not wrong.
- The UI test takes for granted that a click finds a tile far down the Party group, as the
  Night windows test beside it does for Facade.
- The ribbon's width is measured along an arc, so a bent ribbon is a little thinner at its end.

## Left on the to-do

- The tile's picture shows the cones at rest, not half out: `look_preview`
  (`content_previews.rs`) draws every look without music.
- "This look needs the music to move" in the settings while Move with the music is off.
- Pictures of the three cabinets through `lumap render`, the frame time, CHANGELOG, the looks
  page, `docs/terms.json` and the counts in words.

## Line for the looks page

**The door is a loudspeaker**: the door turns into a stack of speakers whose cones move in and out with the bass, and in silence one small lamp stays on.

## Second reading

Read, not built or run. Read against the source: every name, path, visibility, signature and type
in the diff, every loop over `LOOKS` and `GeneratorKind::ALL`, and what fills `AudioPulse`.

Changed in this reading:

- **The dial** ("How far the cones move", 0 to 1, starts at 0.6): declared in
  `GeneratorKind::dial`, in the list of `dial_tests.rs`, drawn by `library::render_dialled`. `draw`
  takes the dial and `travel` reads it from the declaration, so the default is written once.
- **The beat**: `beat_hit` stepped a cone and the ribbons in one frame. `swell` now turns it into
  nothing on the beat, furthest out 0.1 s later, at rest from 0.3 s.
- **The level**: the small cones followed `env`, the bare meter, which jumps from frame to frame.
  They now take less of the same bass and beat. The to-do says they "shiver with the level": they
  do not. The small jump in silence is held back by the bass alone, for the same reason.
- Tests: `a_beat_is_an_eased_swell_and_never_a_step` and
  `the_dial_sets_how_far_the_cones_move_and_starts_where_the_look_does` are new. The tests that
  drew a full beat with `beat_hit` 1 now use the moment it is furthest out, and the pixel-by-pixel
  test goes over the bass with and without a beat, and over a whole beat. The UI test
  finds the dial by its label.

The four checks:

1. FLASH: no pixel is to change by a tenth of full light over the whole range of the pulse (by the
   constants about 0.09 at most, at full travel), so nothing is counted by `flash_tests.rs` at any
   tempo. The writer's worry about songs over 180 beats a minute is unfounded: `PulseFollower`
   (`lumap-session/src/pulse.rs`, `BEAT_GAP_LEAST`) leaves a third of a second between two beats.
   Without music at speed 10 a ribbon passes a place at most 2.3 times a second.
2. WHITE: 191 of 255 in red at most, on the ring; asserted at 200, with over 30 % black.
3. EASING: a beat swells, the jump in silence is eased, the lamp and the sway are sines. No fade-in
   of its own: that is the cue's. The bass is passed on as it is (see below).
4. LOOPS: read against each; the first frame shows lit cones, rings and the lamp, so
   `parity_all_content.rs` does not see it blank.

What is left:

- The bass can still step, under a tenth of full light: at a bar line of a song the show maker
  listened to (`SongBeat::energy_at` is one number a bar), when the sound starts, and when it falls
  under the level that counts as silence. A look has no memory, so only the pulse could ease it.
- As the dome swells its edge passes over a place and back, so a thin ring of the paper may brighten
  slightly twice in one beat, far under a tenth.
- For the lane: the docs gate will likely ask for the look's name in `docs/terms.json` and "How far
  the cones move" in `docs/ordinary-names.txt`.
- Most likely to be rejected: the mean-light test (about 2 % by hand, limit 5 %) and the pixel test
  (about 0.09, limit 0.1) if a colour was reckoned wrong; then turn `DEPTH` down, not the limits.
  The `&dyn Fn` casts read as sound.

Verdict: ready for the proving lane, once a third agent has read `swell`, `travel` and the two new tests.

## Third reading

Read, not built or run: the second reader's commit (8a163d4) against the source, and nothing else
of the change again. The numbers below come from a few lines of arithmetic outside the repository.

- **`swell`.** The time since the beat comes from `beat_hit` alone, as `-0.15 ln(hit)`, never from
  `beat_phase`. Every place that fills `beat_hit` (`PulseFollower::hear`, its branch above 180 beats
  a minute, `LiveEar::snapshot`) lets it fall with the same 0.15 s, so the seconds are right at any
  tempo and with none known. It is 0 at hit 1, 1 at 0.1 s, 0 from 0.3 s and at hit 0, and smooth
  between. The most it moves in one frame of 60 a second is 0.24 (the test allows 0.3).
- **No raw path.** `env` and `beat_phase` reach no pixel; `beat_hit` only through `swell`.
- **The dial.** 0.6 of 0 to 1 is in range, its label is ASCII, its place in the list is that of `ALL`.
  `render` and `render_dialled` at the default both draw at `f64::from(0.6_f32)`: the same frame.
- **The two new tests.** With raw `beat_hit` back in `cabinet`, the frame on the beat and the one a
  third of a second on both differ from rest, so the first fails; with `env` back, its loud moment
  fails. A dial that is ignored fails the second.
- **The gap between beats: the second reading was wrong in part.** `BEAT_GAP_LEAST` holds for lumap's
  own players, a listened song and the outside level meter (all through `PulseFollower::hear`), and
  for `LiveEar` above 180 beats a minute. At 180 or less `follow_with_live` passes `LiveEar`'s
  `beat_hit` on ungated. Its clock may hurry by 18 % (0.28 s between beats at 180), and where it
  snaps to a new tempo a beat may follow another at any distance. A cone caught on its way then
  drops to rest in one frame. A song joined or moved to in the middle of a beat starts a swell
  part way, too. No flash comes of it: by the constants no place changes by more than about 0.091
  of full light over the whole range, whatever the timing.
- Fixed: the comment on `OUT` and `BACK` that promised the gap, the test's comment that did, one
  more assert (what a hurried beat cuts off is under 0.05), and the line above on what to look for
  with a song, which still had the small cones follow the level.

What is left: the ungated beat is `pulse.rs`'s to mend, for every look that rises with
`beat_hit`, and is not mended here. The pixel test is close to its limit (0.091 of 0.1).

Verdict: ready for the proving lane.

## Proving

2026-12-22, by the proving lane, with six other looks on `crew5/integration-1`. It compiled and passed
clippy as it came; nothing in the look was changed.

```
$ cargo nextest run -p lumap-sources generator::library::loudspeaker_door
Summary [   1.059s] 11 tests run: 11 passed, 1128 skipped
$ cargo nextest run -p lumap-app the_door_is_a_loudspeaker_goes
Summary [   0.962s] 1 test run: 1 passed, 1320 skipped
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
- Cost: 3.06 ms a frame in `generator_costs`, in the test build and not a release build (the
  others: 0.00 to 7.59 ms).
- Drag: its dial (how far the cones move) has no drag test: `no_place_changes_by_a_tenth_of_full_light_whatever_the_music_does` holds each place under a tenth over the music, not over a moving dial.
- Not done: nobody has looked at its picture, on a screen or on the rig.
