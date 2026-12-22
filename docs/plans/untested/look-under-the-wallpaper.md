# Under the wallpaper

Written 2026-12-22 by reading. Not built, not run, not measured, never looked at. The numbers below
were worked out by hand.

## Files changed

- `crates/lumap-sources/src/generator/library/under_the_wallpaper.rs`: new, the drawing.
- `crates/lumap-sources/src/generator/library/under_the_wallpaper_tests.rs`: new, its tests.
- `crates/lumap-sources/src/generator/library/mod.rs`: the `mod` line, an arm in `render` and one in
  `render_told` (it has a dial and reads the hour, so `render_dialled` is left as it was).
- `crates/lumap-core/src/project/source_types.rs`: the variant `UnderTheWallpaper`.
- `crates/lumap-core/src/project/generators.rs`: `ALL` (64), category Illusions, label, dial, `knows_the_hour`.
- `crates/lumap-core/src/looks.rs`: the look, last of the illusions.
- `crates/lumap-core/src/looks_tests.rs`, `project/tests.rs`, `project/dial_tests.rs`: the lists and counts
  that name every look, and one new test of the dial.
- `crates/lumap-app/src/editor/ui_tests/looks_tests.rs`: one new test.
- `todo/room-lump-under-the-wallpaper.md`: new, the room-wide half.

The project format does not change: patterns are saved by name, in snake case, and no old file holds
this one, so `SCHEMA_VERSION` stays. An older lumap cannot read a show that uses it, as with every new look.

What it does: torn-edged paper with sage and cream stripes, there at once. A lump swells up near a
bottom corner in the first second. A round is ten seconds: five dashes of 0.75 s with a stop after each,
then a nap. It never goes the same way twice. Three creases smooth out behind it. From 23:00 to 05:00
a second one dashes twice while the first naps. A beat is a small hiccup.

## Tests written

`cargo nextest run -p lumap-sources generator::library::under_the_wallpaper` runs:

- `the_lumps_never_leave_the_paper_and_never_jump`
- `it_runs_naps_and_never_goes_the_same_way_twice`
- `the_stripes_bend_round_the_lump_and_run_straight_elsewhere`
- `the_count_of_rises_sees_a_flash`
- `everything_on_the_paper_is_within_a_tenth_of_full_light`
- `no_place_ever_changes_by_a_tenth_of_full_light_whatever_it_is_told`
- `no_place_flashes_at_the_fastest_either_way_with_music_and_two_of_them_at_night`
- `only_one_moves_at_a_time`
- `dragging_the_dial_end_to_end_in_a_second_flashes_nothing`
- `nothing_is_near_white_and_the_crest_is_the_brightest_thing`
- `the_paper_is_there_at_once_and_the_lump_swells_up_softly`
- `it_is_drawn_on_any_shape_the_same_each_time_and_its_torn_edge_ends_in_black`
- `the_dial_is_how_big_the_lump_is`
- `late_at_night_there_are_two`
- `a_beat_is_a_hiccup_and_not_a_flash`

`cargo nextest run -p lumap-core looks dial_tests project::tests flashing` runs the changed lists and
`the_lump_under_the_wallpaper_is_3_to_12_cm_on_a_door`.

`cargo nextest run -p lumap-app under_the_wallpaper_goes_on_a_surface_shows_its_lump_size_and_one_undo_takes_it_off`
clicks the tile, finds the dial and undoes it.

The four safety rules, by how it is drawn:

1. **At most three rises a second.** Nothing on the paper can rise by a tenth of full light at all: see
   "Second reading".
2. **Never white.** The crest is at most 100 of 255; the lit part is under 4 % of the picture with the
   largest dial and two lumps.
3. **Eased.** The lump swells up over 0.9 s, the second one over 72 seconds of the clock; creases fade. It has
   no loop, so there is no seam. An hour set by hand across 23:00 or 05:00 cuts the second one in or out once.
4. **The tests that go over every look**, read, and expected to pass:
   - `looks_tests.rs`: unique name, label is the look's name, in the list that moves with the music, count 60.
   - `dial_tests.rs`, `project/tests.rs`: lists and counts changed to hold it.
   - `flashing.rs`: it has no rate there, so it runs as fast as it is set; no cycle.
   - `flash_tests.rs`: no place changes by a tenth of full light.
   - `wall_tests.rs`: square until told its shape; at 12 and 20 seconds it only moves on.
   - `generator/mod.rs`: at 1.25 s it is up and about to dash, at 2.3 s it is elsewhere, so the two differ;
     tint and alpha go through `Canvas::paint`; the cost test is the least sure of these.
   - `helpers_tests.rs`: told nothing, or at its default dial, it is the plain picture.
   - `illusions.rs` and `looks.rs` tests: it is in `library/`, over 40 of 255, and honours the tint.
   - `parity_all_content.rs`: the paper is lit from the first frame, so it is not blank.
   - `ui_tests/looks_tests.rs`: nothing there counts the looks.

## To check by hand in the app

- Library, Looks, Illusions: the tile shows striped paper and a lump, and has the music badge.
- `lumap render` at a door's shape: does the lump read as a swelling, not as a glowing ball?
- Drag "Lump size, in cm on a door 80 cm wide" while it runs. It should grow without a cut.
- The words of the dial: is that label too long beside its slider?
- Cost: `cargo test -p lumap-sources --release -- --ignored --nocapture generator_costs`, and 960x540.

## To check on the real rig

- On a door from 3 m: the stripes can be seen (they are held dim) and the lump is seen to push them.
- The torn edge on a door with real edges, and on an open wall.
- Whether a dash of 0.75 s startles in a pleasant way.

## Least sure of

- Everything about compiling. Most likely to be refused: inferred closure and number types in the tests,
  a pedantic lint, the `const { assert!(..) }` in one test.
- The paper is 0.30 at its brightest and the crest 0.39, not the "about half light" with a bright crest the
  to-do asks for. That is what keeps the whole look out of the count of flashes. If it is too dim on the
  wall, raising `CREAM` or `CREST` breaks `everything_on_the_paper_is_within_a_tenth_of_full_light`.
- At the 256 pixels a square look is drawn at, a 6 cm lump is 19 pixels across and its stripes 13.
- The second lump can sit where the first passes. The light there is the greater of the two, not the sum.
- Four sizes of the paper are kept (about 0.8 MB each at 256 by 256) behind one lock. More than
  four sizes at once would bake the paper every frame.
- The stripes and the dial take the picture's short side for an 80 cm door. On a small panel the lump is
  smaller than its centimetres, as the dial's name says.

## Left on the to-do

- **It does not dash on the beat, and does not stop when the song stops.** This is the to-do's own "moment".
  A look is a function of the time and this instant's music: it cannot remember that the song stopped.
  The one way there is, `cycle` and the song lock, needs a path that repeats exactly, cuts when a song is
  scrubbed, and slides up to half a round in one beat, which would run several dashes together.
- The path keeping out of holes in a surface's masks ("runs round the light switch"): part 2.
- The room-wide half: now `todo/room-lump-under-the-wallpaper.md`.
- "The creases take a minute to smooth out": here they take two to four seconds.
- `Speed` and `Tint` are the app's own settings; the app offers speed 0 to 4, not 0.5 to 2.
- Its words in `looks/occasions.rs`, the still picture, the renders and the frame times.

What the to-do says that is not so: the setting is called "Animation speed", not "Speed";
`generator/mod.rs` has 944 lines now, not 924; and `flash_tests.rs` asks for speed 10 but draws a
kind no faster than `flashing.rs` allows. The files in its front matter are the room-wide half's, as its review
says itself.

## Line for the looks page

Under the wallpaper: striped paper covers the surface and something is running about beneath it. Best on a
door, a panel or a wardrobe side; on an open wall it is a torn patch.

## Lines the lane must add

- `docs/terms.json`, beside the other looks:
  `{"name": "Under the wallpaper", "also": [], "how": "N", "goes_to": "design/looks.md#scenes-and-illusions", "group": "Looks", "says": "A look. Something is running about under the paper. Best on a door, a panel or a wardrobe side; on an open wall it is a torn patch."},`
- The dial's name, where the docs list them (`docs/design/looks.md`, `docs/design/library.md`,
  `docs/ordinary-names.txt`): `Lump size, in cm on a door 80 cm wide`.
- `crates/lumap-core/src/looks/occasions.rs`, if wanted: `"Under the wallpaper"` in the looks for
  `halloween` and for `kids`.
- The counts of looks (60) and patterns (64), the still picture and `CHANGELOG.md`.
- The optical illusions go from 7 to 8: `docs/design/looks.md` ("*Illusions* (7 optical illusions ...)", and the list of their
  names under "Scenes and illusions").

## Second reading

Read 2026-12-22 by someone who did not write it. Not built, not run. The numbers come from a throwaway copy
of the drawing in another language, not from this code.

**What was wrong.** The look was safe only because `flashing.rs` held it to speed 3. Let go at speed 10, the
writer's bright lump at its largest, with two of them and a beat that jumps, raised a place four or five times in one
second (three runs of four seconds, 64 by 64). At speed 3 it was three, with nothing to spare. The hiccup alone moved the
crest by 0.063 of full light, not the 0.085 worked out by hand.

**What changed.**
- `under_the_wallpaper.rs`: the colours. The darkest thing on the paper (sage on the lump's dark side) gives 0.020 of
  full light and the top of the crest 0.117, both rounded outwards, so the whole look lives inside
  0.097, under the tenth that counts as a rise. No speed, pulse, size or hour can make even one. `LIT` is gone
  (the lit side may reach the crest), `DARK` is 0.3, and the lump rests at 0.80 to 0.84 of its height so a
  beat can still be seen (0.016 of full light).
- `flashing.rs`: the arm is taken out; the file is as it was. The speed warning goes with it, and the
  music is no longer heard softly at speed.
- `draw`: a `match` with a block in its `None` arm is now `if let ... else` (clippy, `single_match_else`).
- The tests: the ones that asked for three rises or fewer now ask for none, at speed 10 and -10, with a pulse that
  steps six times a second, and for a drag of twenty steps. New: the darkest and brightest each place ever is, over 400
  unrelated pictures, are under a tenth apart; and the counter of rises is shown to see a flash. The limits that
  named the old bright crest (`lit > was + 0.2`, 150 to 215 of 255) are now 1.5 times the paper and 90 to 100.

**The price.** The lump is dimmer: about 1.7 times the light of the cream paper beside it, where it was over four.
In a small picture drawn by the copy it still reads as a swelling, less as a ball. Whether it does from 3 m is for
the wall. A brighter crest would need paths that never cross one place more than three times in eight slots.

**The four checks.**
1. FLASH: by the colours alone, above. A stripe pushed past a place is a step of 0.024 (cream 0.063, sage 0.039).
   Copy: no rises at speed 3, 10 and -10, one lump and two, 6 and 12 cm, with a pulse of 0 or 1 at random
   each picture, and none in the twenty-step drag; the widest range of any place was 0.093.
2. WHITE: nothing over 100 of 255; the lit side is under 2 % of the picture; asserted.
3. EASING: the paper is there at once, as the to-do asks; the lump swells up over 0.9 s, by under 0.003 a
   picture. Between slots, rounds and the ends of creases every formula meets itself, so there is no seam. The second
   lump swells over 72 seconds of the clock at 23:00 and at 05:00. The hour is told before each poll, so a show opened at
   midnight has it from the start. **Not eased:** an hour held or let go by hand across 23:00 or 05:00 puts the second lump in or
   out in one picture. It is under a tenth of full light and a hundredth or two of the picture; a look
   cannot remember, so it stays.
4. LOOPS: read against `looks_tests.rs`, `dial_tests.rs`, `project/tests.rs`, `flash_tests.rs`, `wall_tests.rs`,
   `helpers_tests.rs`, `generator/mod.rs`, `illusions.rs`, `looks.rs`, `parity_all_content.rs` and the app's looks and content tests.
   The paper lights the first frame. Red reaches 94 at 48 by 48, over the 40 asked for. No test pins how many illusions
   there are (`parity_all_content.rs` asks for 7 or more). `render_told` takes this look first and hands every
   other kind on as before; another look that reads the hour adds its arm above the `_`.

**Most likely to be refused by a build.** A pedantic lint in the tests. The cost test is unmeasured.

**Verdict:** ready for the proving lane. The change to the drawing is colours and three numbers, no new logic.
