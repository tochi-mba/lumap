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
   test checks each pixel over the range of the pulse. **Read this strictly:** a cone's shading
   does still move by less than a tenth on every beat, so in a song over 180 beats a minute (the
   beat finder goes up to 195) a place brightens slightly more than three times a second. A look
   is drawn from the pulse alone and cannot leave beats out. Without music, at speed 10, the lamp
   brightens 1.25 times a second and a swaying ribbon passes a place at most 2.3 times.
2. **White.** The brightest thing is the copper ring, 0.75 in red by the numbers in the code.
3. **Easing.** Nothing appears or leaves inside the look. The jump in silence rises over 0.15 s
   and falls over 0.75 s. The sway and the lamp are plain sines, so there is no seam. A beat moves
   the cone at once, as `beat_hit` does, by less than a tenth of full light. **The look has no
   fade-in of its own**: see "Least sure of".
4. **The tests that go over every look.**
   - `looks_tests.rs`: unique name, has a look, label is the look's name, plain source id, counts.
     It has no `cycle`, so no beats per cycle.
   - `dial_tests.rs`: it has no dial, so the list of three stands.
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
- With a song: the big cone follows the bass, the small ones the level, the ribbons lift. Without:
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

- **The dial, "How far the cones move".** `library::render` is not given the dial, and
  `generator/mod.rs` and `helpers.rs` are not this change's to edit. Declaring it in
  `GeneratorKind::dial` now would show a slider that does nothing, so it is not declared; the
  cones move 0.6 of the way. The drawing takes it already (`cabinet`, its last argument). To wire it:
  - `library/mod.rs`: `pub(super) mod loudspeaker_door;`
  - `loudspeaker_door.rs`: `pub(in crate::generator) fn cabinet`
  - `helpers.rs`, in `render_tuned` (and `library` in its `use super::{..}`):
    `(GeneratorKind::LoudspeakerDoor, Tuning { dial: Some(d), .. }) => library::loudspeaker_door::cabinet(t, Canvas::new(width, height), color, pulse, f64::from(d)),`
  - `generators.rs`, in `dial`: `Self::LoudspeakerDoor => Some(Dial { label: "How far the cones move", range: (0.0, 1.0), default: 0.6, whole: false }),`
  - `TRAVEL` must then be the same number as that default (`f64::from(0.6_f32)`), or
    `a_dial_at_its_default_draws_the_look_it_always_was` may differ by a step.
  - `dial_tests.rs`: the kind in the list of looks with a dial, last, after `WindowLight` (the order
    of `ALL`).
- The tile's picture shows the cones at rest, not half out: `look_preview`
  (`content_previews.rs`) draws every look without music.
- "This look needs the music to move" in the settings while Move with the music is off.
- Pictures of the three cabinets through `lumap render`, the frame time, CHANGELOG, the looks
  page, `docs/terms.json` and the counts in words.

## Line for the looks page

**The door is a loudspeaker**: the door turns into a stack of speakers whose cones move in and out with the bass, and in silence one small lamp stays on.
