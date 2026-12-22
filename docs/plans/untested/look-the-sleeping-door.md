# The sleeping door

A new Library look, written 2026-12-22. Not built and not run: no Rust here has been compiled. What
was run is a Python transcription of the same formulas, kept outside the repository: its pictures were
looked at (three faces, asleep, half awake, awake, and a tile), and the numbers marked (Python)
come from it.

## Files changed

- `crates/lumap-sources/src/generator/library/sleeping_door.rs`: the drawing (new).
- `crates/lumap-sources/src/generator/library/sleeping_door_tests.rs`: its tests (new).
- `crates/lumap-sources/src/generator/library/mod.rs`: the `mod` line, the arm in `render` and the arm
  in `render_dialled` (whose placeholder body it replaces).
- `crates/lumap-core/src/project/source_types.rs`: `GeneratorKind::SleepingDoor`.
- `crates/lumap-core/src/project/generators.rs`: `ALL` (64), category Facade, label, dial.
- `crates/lumap-core/src/project/tests.rs`: the count (64). `project/dial_tests.rs`: the list of dials.
- `crates/lumap-core/src/looks.rs`: the `Look`, at the end of the facade ones.
- `crates/lumap-core/src/looks_tests.rs`: the count (60) and the list of looks that move with the music.
- `crates/lumap-app/src/editor/ui_tests/looks_tests.rs`: one new test at the end.
- `todo/look-the-sleeper.md`: new, the whole-wall half, moved out of `todo/look-the-sleeping-door.md`.

No schema bump: `SCHEMA_VERSION` guards the shape of old files, and no old file holds the word
`sleeping_door`. An older lumap cannot open a show that uses it, as with every new look. No other
`match` on `GeneratorKind` lacks a `_` arm but `category` and `label`.

## The four things about people

1. **Light rising three times a second.** Every colour on the door lies between `DARK` (0.044 of full
   light) and `WOOD` (0.133). `flash_tests.rs` counts a rise of a tenth or more. Over five pulses,
   seven moments and both ends of the dial no pixel's darkest and brightest were more than 0.090
   apart, at four shapes and three tints (Python). So no two frames make a flash, next to each other or
   not: a song that cuts in and out, a dial dragged end to end, a clock put on. A tint only takes
   parts away, and each colour's parts are all at least `DARK`'s, so it narrows the gap. Below the size of a flash,
   the breath swells twice a second at speed 10, and the brows sink and rise with it while the door is awake
   (the writer had them nod on the beat: see "Second reading").
2. **Never white.** At most 149 of 255 in any part with a white tint; about 0.13 of full light.
3. **Eased.** Lids, blinks, peeks, brows and breath are smooth in the time and in the pulse, and the breath
   comes round where it began. Two things a look cannot ease are under "Claims" below. The look has no
   fade-in of its own: a cue's crossfade does that, and black at 0 s would fail
   `all_45_looks_render_end_to_end_through_source_set_and_scene`.
4. **Tests that loop over every look**, read one by one:
   - `looks_tests.rs`: unique name, a look for the kind, label is the look's name, plain id; no `cycle`.
   - `dial_tests.rs`: its dial is the fourth in the list, 0 to 1, starts at 0.5, plain ASCII.
   - `project/tests.rs`: unique label, count.
   - `project/flashing.rs`: no rate of its own, so it runs at up to speed 10.
   - `flash_tests.rs`: no place can turn by a tenth (point 1).
   - `wall_tests.rs`: only the breath moves at 12 and 20 s, and it has no seam; `native_size` is the
     square default. The look is not one of those held to true black.
   - `generator/mod.rs`: same picture twice; 1.25 s and 2.3 s differ in 45 % of the bytes at 32 pixels
     (Python); tint and alpha go through `Canvas::paint`; it takes any shape. Its cost against
     the others is **not known**.
   - `looks.rs` and `illusions.rs` tests: the first asks `library::render`; the second is not for it.
   - `helpers_tests.rs`: `render` draws with no dial, which is the dial's default, so both loops hold.
   - `parity_all_content.rs`: lit from the first frame.
   - the app's `looks_tests.rs`: no loop over looks; its own new test.

## Tests written

`cargo nextest run -p lumap-sources generator::library::sleeping_door` runs:

- `the_lids_are_shut_in_silence_and_open_at_full_bass`
- `one_eye_opens_before_the_other_and_a_light_sleeper_wakes_to_less`
- `nothing_on_the_face_steps_from_one_frame_to_the_next`
- `it_half_opens_one_eye_every_few_minutes_and_never_when_it_sleeps_deeply`
- `the_shape_picks_the_face_and_the_face_fits_it`
- `it_breathes_every_five_seconds_and_a_wide_one_snores`
- `no_pixel_can_flash_whatever_the_music_the_dial_and_the_clock_do`
- `no_mix_of_its_colours_can_flash_under_any_tint`
- `it_is_warm_lit_to_its_edges_and_never_near_white`
- `the_dial_starts_where_the_look_does`

`cargo nextest run -p lumap-app the_sleeping_door_goes_on` runs
`the_sleeping_door_goes_on_the_chosen_surface_with_its_dial_and_one_undo_takes_it_away`.

Changed: `cargo nextest run -p lumap-core looks project`. The loops over every look:
`cargo nextest run -p lumap-sources generator` and
`cargo nextest run -p lumap-render --test parity_all_content`.

## To check by hand in the app

- Library, Looks, Facade: the tile reads as a face asleep at tile size, and has the music badge.
- On a door, a shelf and a square: two eyes at head height; eyes far apart and a snoring mouth; one eye.
- With a song: one eye opens, then the other. Is it over a second or two, or do the lids jump at
  each bar (see "Claims")?
- "How lightly it sleeps" at 0: it never opens an eye in silence. At 1 it opens one right up.
- Frame time in a release build: 600 frames at 960x540, median, worst and first.

## To check on the real rig

- It is dim on purpose. Does the face read on a real door with the lights as they are in the evening?
- Charming or sinister, awake and with one eye half open, at night, to somebody not told?
- Does it seem to look at people on both sides of the room at once?
- Does the breath show from across the room?

## Least sure of

- How it looks on a wall. The sizes and colours were chosen from the Python pictures; the to-do's
  "try three faces on the wall and keep one" has not been done.
- How loud a usual song's last bar is, so how open the eyes stay: as it comes, the lids start at 0.2
  and are open at 0.7 of the loudest it has lately been.
- The cost. Nothing is baked but the grain's row, though the to-do says the lit door and face are.
- Whether the breath, a change of up to a seventh of the wood's brightness on the rim of a swelling, is seen.
- Lines a compiler or clippy may dislike: the `find_map` in `draw` that hands out `&Eye`; the
  `match` in `render_dialled` with one arm and `_`; in the tests, the closures `most` and `widest`,
  and `flat_map(|p| &p[..3])`.
- The UI test takes for granted that a click finds a tile in the Facade group, as the Night windows
  test does, and that Undo from the look's settings takes the look off the wall.

Claims in the to-do that were found false or could not hold:

- `AudioPulse::bass` "opens the lids over a second or two with no memory needed", and "when the song
  stops the lids sag shut". Not always. For a song the show maker listened to, `bass` is the loudness of
  the bar that plays (`energy_at` in `beatmap.rs`), which steps at each bar line; and the whole pulse
  is nothing at once when the sound falls silent (`PulseFollower::hear`), so the lids then shut in one
  frame. A look remembers nothing and cannot smooth it; the pulse would have to. It cannot flash
  (point 1), but it is a snap, not a sag.
- With Move with the music off "it never wakes", and yet in silence it "half opens one eye every few
  minutes": a look is not told which of the two it is. It peeks in both, and the dial at 0 stops it.
- "Small gets one big eye": a look is told its shape, never its size. A surface nearly square gets it.
- "Tint (default warm wood)": the wood is drawn in and the tint is white, because eyes tinted with the
  wood would not be cream.
- `brightest` and `black_share` are private to `wall_tests.rs`; the tests here have their own asserts.
- The relief in `topography.rs` is in lumap-vision; `relief` in `generator/helpers.rs` needs a layer a
  frame. The few shadows here are worked out by hand instead.

## Line for the looks page

**The sleeping door**: a door with two closed eyes that breathes slowly, and wakes one eye at a time when you play a song.

## Lines the lane must add

- `docs/terms.json`, group Looks, name "The sleeping door": "A look. A door with a face asleep on it that breathes slowly. Play a song and it wakes up. For a door, a shelf back or a panel."
- Its dial's label, wherever dial labels are listed: "How lightly it sleeps" (0 to 1, starts at 0.5; at 0 it never opens an eye by itself).
- `CHANGELOG.md`: "New look: The sleeping door."
- The final counts of kinds, looks, dials and looks that move with the music.

## Left on the to-do

- Three faces tried on the wall and one kept; renders through `lumap render`; the frame time.
- The hint "Off: it only sleeps" on Move with the music: that hint is the same for every look
  (`music_toggle` in `source_settings.rs`), and is only true with the dial at 0.
- Lids that sag shut when the song stops, once the pulse a look is given is smoothed, silence included.
- The whole-wall half is its own to-do now, `look-the-sleeper`.

## Second reading

Read 2026-12-22 by somebody who did not write it. Nothing was built or run but a new Python copy of the
formulas, kept outside the repository, `rustfmt` and `todo.py check`.

**Fixed**

- `library/sleeping_door.rs`, `mood`: the brows nodded once a beat, over three times a second in a song
  past 180 beats a minute. They now sink and rise with the breath while the door is awake: once in five
  seconds, twice a second at speed 10. This departs from the to-do ("the beat nods the brows"): under a
  tenth of light, but a twitching face at eye height. The beat now moves nothing.
- `sleeping_door_tests.rs`: that the beat's phase and hit change nothing on an awake door; the limit
  on a brow's step halved (0.16 to 0.08); a new test, `no_mix_of_its_colours_can_flash_under_any_tint`.
- The words above and in the file's head that said otherwise.

**The four checks**

1. **Flash: holds by construction, for every tint.** All that is drawn is a mix of six colours (wood, wood
   less `DEEPEST`, cream, iris, brow, dark). Light curves upwards with a colour's parts, so a mix gives at most what
   the brightest of the six gives; every part of each is at least `DARK`'s, so none gives less than `DARK`.
   With a white tint that is 0.133 less 0.044, 0.089. A tint is held to 0..1 (`Ink::of`), and any tint
   makes the gap smaller. The dither of a pixel never changes, so bytes add at most one step to each part:
   0.0905 at worst over 1331 tints. The new test asserts this. The writer's test does assert each pixel's
   largest less its smallest, over five pulses, seven moments, three dials and three tints; my copy with random
   bass, dial and time found 0.0895 at most. The lids' snap is inside it.
   It is true of the look's own picture, which is what `flash_tests.rs` measures. An output with brightness,
   contrast or gain above 1, or gamma, and an Add blend over another picture, widen it past a tenth, as they do for
   every look; then only the lids could still move faster than three times a second, and only as the pulse does.
2. **White:** 146 of 255 is the most in any part; asserted under 150.
3. **Easing:** breath, brows, peeks and blinks are smooth and come round. The lids are as smooth as `bass`.
4. **Loops:** each looping test was read against it. `parity_all_content` counts a pixel with any part above 4 of 255
   as lit and wants more than 20: every pixel here has at least 68 of red. No test counts the looks of
   a category. The pinned 64 kinds, 60 looks, four dials and thirteen dancing looks agree with the lists.

**Also checked:** the dial at 0 multiplies the peek by nothing, and is tested over twelve turns. `render_dialled` has the
form the brief gives. `find_map` hands out `&Eye` from the closure's own `Vec`: sound. `flat_map(|p| &p[..3])`
is sound too, as `&[u8]` is `IntoIterator` over `&u8`. `most` and `widest` return owned values. The look uses no camera and
nothing from lumap-vision; it draws a face, and never a person's.

**Risks left**

- `PulseFollower::hear` gives `QUIET` in every frame under 0.01 of full level, and the bar's level again in the next one that
  is not. A sparse song with true silence between its beats would snap the lids shut and open on each beat. It is not a
  flash, but it is not a sleepy eye either, and only the pulse can cure it: `pulse-silence-eases`.
  Until then, try such a song before this look is shown at night.
- With a pure red tint the lids' colours differ by enough red light to count under the separate rule for saturated red, which
  `flash_tests.rs` does not measure for any look. It would need that same snapping, and the eyes to fill a
  quarter of the view.
- Cost and how it looks on a wall: not known.
- What a build is most likely to reject: nothing certain; the UI test's finding of the slider by its label.

Verdict: ready for the proving lane.
