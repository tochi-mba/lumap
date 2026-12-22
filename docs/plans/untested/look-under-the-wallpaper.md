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
- `crates/lumap-core/src/project/flashing.rs`: a rate of 1 a second, which holds it to speed 3.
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
- `no_place_brightens_more_than_three_times_a_second_at_the_fastest_with_music`
- `no_place_brightens_more_than_three_times_a_second_with_two_of_them_at_night`
- `only_one_moves_at_a_time_and_four_dashes_take_over_a_second`
- `the_paper_its_creases_and_the_dark_side_are_within_a_tenth_of_full_light`
- `dragging_the_dial_end_to_end_in_a_second_flashes_nothing`
- `nothing_is_white_and_only_the_crest_is_bright`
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

1. **At most three rises a second.** The brightest paper gives 0.110 of full light and the darkest thing on it
   (a sage stripe on the lump's dark side) 0.018, so nothing among them reaches the tenth that
   counts as a rise. Only the lump's lit side does. On a straight dash that light is one hump at any
   place, so a place rises at most once a dash. Only one lump dashes in a slot of 1.25 s. At speed 3, the
   most `flashing.rs` lets it run, four dashes span a second or more. No song sets its clock (it has no
   `cycle`), so the slide in `song_lock.rs` cannot hurry it. The hiccup and the breathing together
   change the crest by about 0.085, by hand.
2. **Never white.** The crest is at most 0.79 red; the lit part is under 4 % of the picture with the
   largest dial and two lumps.
3. **Eased.** The lump swells up over 0.9 s, the second one over 72 seconds of the clock; creases fade. It has
   no loop, so there is no seam. An hour set by hand across 23:00 or 05:00 cuts the second one in or out once.
4. **The tests that go over every look**, read, and expected to pass:
   - `looks_tests.rs`: unique name, label is the look's name, in the list that moves with the music, count 60.
   - `dial_tests.rs`, `project/tests.rs`: lists and counts changed to hold it.
   - `flashing.rs`: held at 3, over the 1.2 asked for; no cycle.
   - `flash_tests.rs`: a lump is a few hundredths of the picture and that test counts a quarter of it.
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
- Every limit in the tests was reasoned by hand. The nearest ones: 0.1 for the hiccup, 4 % bright, at least
  four bent pixels along one line.
- The paper is about 0.37 at its brightest, not the "about half light" the to-do asks for. That is what
  keeps its dark side out of the count of flashes. If it is too dim on the wall, raising `CREAM` breaks
  `the_paper_its_creases_and_the_dark_side_are_within_a_tenth_of_full_light`.
- At the 256 pixels a square look is drawn at, a 6 cm lump is 19 pixels across and its stripes 13.
- `flashing.rs` says its rate is for kinds where a quarter of the picture flashes. Here it is used only to cap
  the speed, so over speed 3 the settings say the look "would flash", which is more than is true.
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
- The counts of looks (60) and patterns (64), the illusions (8), the still picture and `CHANGELOG.md`.
