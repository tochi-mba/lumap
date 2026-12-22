# look-a-cloud-of-its-own

Written 2026-12-22 by reading. Not built, not run. This is the first part of the to-do: the storm
(its default mood), whole. The mood dial and the weather widget are left (see the end).

The formulas were copied into a throwaway Python script to choose the numbers and to look at the
picture. That script is not in the repository, and it proves nothing about the Rust.

## Files changed

- `crates/lumap-sources/src/generator/library/cloud_of_its_own.rs` (new: the drawing)
- `crates/lumap-sources/src/generator/library/cloud_of_its_own_tests.rs` (new: its tests)
- `crates/lumap-sources/src/generator/library/mod.rs` (its `mod` line and its arm)
- `crates/lumap-core/src/project/source_types.rs` (`GeneratorKind::CloudOfItsOwn`,
  `cloud_of_its_own` in a file)
- `crates/lumap-core/src/project/generators.rs` (`ALL` is 64, category Nature, label)
- `crates/lumap-core/src/looks.rs` (one `Look`, at the end of the Nature looks)
- `crates/lumap-core/src/looks_tests.rs` (60 looks; the pinned list of looks that move with the
  music)
- `crates/lumap-core/src/project/tests.rs` (`ALL.len()` is pinned there too: 64)
- `crates/lumap-app/src/editor/ui_tests/looks_tests.rs` (one test)
- `todo/look-a-cloud-of-its-own.md` (what is left)

No match on `GeneratorKind` without a `_` arm was found outside `generators.rs`. `SCHEMA_VERSION`
is not changed: the kind is a new name in an enum, so every old file reads as before. An older
lumap refuses a file that uses it, as with every look added so far.

## Tests written

All but the last: `cargo nextest run -p lumap-sources generator::library::cloud_of_its_own`

- `the_water_never_passes_a_fifth_of_the_height_and_drains_away`
- `the_lightning_is_one_slow_swell_in_twelve_seconds`
- `the_music_makes_the_lightning_stronger_and_a_beat_changes_nothing`
- `the_rain_the_boat_and_the_edge_of_the_water_are_dimmer_than_a_flash`
- `no_pixel_brightens_more_than_twice_a_second_at_ten_times_its_speed_whatever_the_music`
- `nothing_is_near_white_and_most_of_the_picture_is_black`
- `it_comes_up_softly_and_the_round_comes_round_without_a_jump`
- `it_rains_itself_down_to_a_wisp_that_looks_pleased_under_a_rainbow_and_grows_back`
- `it_wanders_a_shelf_and_stays_inside_every_picture`
- `the_same_moment_is_the_same_picture_at_any_size`

In the app: `cargo nextest run -p lumap-app the_cloud_of_its_own_goes_on_the_chosen_surface`

Changed pins: `cargo nextest run -p lumap-core looks project`

### The four checks for a room with people in it

1. **Brightness rises at most three times a second.** Drawn anew by the second reader: see
   FLASH under Second reading.
2. **Nothing is white.** Overlapping lights take the brighter of the two and never add. The
   brightest thing is the cloud, by the numbers at most 0.87 of full light. The test asserts 216
   of 255 at most, and over half the picture true black.
3. **Eased.** It comes up from about a third of its light over two seconds. The rain, the water,
   the boat, the sun and the rainbow each fade or grow. The round (180 s) ends in the state it
   began in, and the drops, waves and drift do not restart with it.
4. **The tests that loop over every look or kind**, read one by one:
   - `flash_tests.rs`, `no_generator_flashes_more_than_three_times_a_second_at_any_speed`: as in 1,
     and a drop is far under a quarter of the picture.
   - `wall_tests.rs`, `no_look_jumps_where_its_loop_comes_round`: nothing restarts at 12 s or 20 s.
     `a_scene_from_a_tall_photograph_is_drawn_tall`: its own size is the square 256.
   - `generator/mod.rs`: a pure function of time and music, moves between 1.25 and 2.3 s, keeps
     the tint and alpha (`Canvas::paint`), draws the size asked for; quiet music is the same
     picture. `no_generator_costs_many_times_what_the_others_do` is timed: expected to pass, not
     known.
   - `helpers_tests.rs`: it has no dial, so `render_tuned` falls through to `render_live`.
   - `generator/looks.rs`: the line it needs for `library/` is in `crew5/base`.
   - `looks_tests.rs`, `project/tests.rs`: the three pinned lists are changed.
     `project/dial_tests.rs`: no dial, no beginning, no hour, so its lists stand.
   - `project/flashing.rs`: it has no arm there and no cycle, so it runs up to speed 10.
   - `parity_all_content.rs`: only needs over 20 lit pixels at 64 by 36 on the first picture,
     which is the dim one: about 200 by the script.

## To check by hand in the app

- The tile in Library, Looks: does it read as a cloud raining at that size? It has no face when
  it is that small, on purpose.
- Put it on a square, a shelf and a door and watch a round at speed 3 (one minute).
- `lumap render` at the three shapes, at about 3, 50, 96, 122 and 150 seconds.
- Set the speed to 10 over OSC (`/source/<id>/speed`): it looks hurried, and nothing flickers.
- The settings show no *Keep the song's beat* for it: it has no beat.
- Release-build frame time at 960 by 540, 600 frames: median, worst and first. The target is 8 ms.

## To check on the real rig

- The rain on a real frame: fat enough from across the room?
- The water sits on the frame's real bottom edge.
- The lightning in the dark is a glow, and nobody flinches.
- The cloud's cool grey on a painted wall, and on a round lamp whether its top is cut off.

## Least sure of

- That it compiles. What a compiler or clippy might refuse first: the array of six functions in
  `it_comes_up_softly_...`; `g.size`, a private field of `GeneratorSource`, set from a module two
  levels down; a `&Arc<Frame>` handed to a closure that takes `&Frame`.
- At speed 0 from the start it is held on its first, dim picture.
- `drawn_pulse`, `SongLock` and `configure_project` were read, not tried.
- That "a cloud, a third of the surface wide" is right: it is 0.4 of a square, at most 0.66 of
  the short side on a wide surface.

## Left on the to-do

- The moods (drizzle, snow) and their dial; following the weather widget, and its words in the
  settings. Both need files this change may not touch: `generator/helpers.rs` for the dial,
  `source_set.rs` for the words. Nothing in the app offers them yet.
- The UI test for the dial and for the words about a missing widget.
- `docs/design/looks.md`, the changelog, What's new, and the count of looks in words.

Claims in the to-do that are not so:

- `configure_project` cannot read the widget for a look as it stands: `GeneratorSource` does not
  implement it.
- `brightest` and `black_share` are private to `wall_tests.rs`, so the asserts here have their own.
- Three lists it does not name are pinned as well: `ALL.len()` in `project/tests.rs`, the looks
  that move with the music in `looks_tests.rs`, and the modules in `generator/looks.rs`.

## Line for the looks page

**A cloud of its own**: One small cloud rains itself down to a wisp over rising water and a paper
boat, then the sun and a rainbow come out and it grows back.

## Second reading

Read 2026-12-22 by an agent that did not write it. Not built, not run. The formulas were ported to
a throwaway Python script (not in the repository) to count rises; the script is not the Rust.

**The fault found.** Three rises a second were counted at speed 3 with no margin, and
`flashes_per_second` did not hold the look when a song did: `SongLock` puts the phase itself, and at
8 beats a cycle a song at 300 beats a minute ran it at speed 5. Drawn at speed 10 the first version
rose 7 times a second at one place. The lightning also followed `bass` for half its light, which
would step if `bass` stepped.

**What was changed, by the second reader** (new logic is small, new numbers are many; a third agent
should read them), all in `library/cloud_of_its_own.rs`:

- lightning once in 12 s (was 8), rising over 2 s (was 0.6), falling over 3 s, and adding 0.1 at
  most (was 0.25) to a cloud a little greyer in the rain, so that a glow is less than a flash;
- the rain, the water with its edge, and the boat, all dimmer than a flash;
- the cloud wanders 0.006 a second at most, only in the first 90 s of a round, and sits still as a
  wisp (`WANDER`, `WANDERS`, and `stride` and `gone` in `Cloud::at`: this is the new logic). It
  takes some rounds to go the length of a shelf;
- the bob takes 24 s (was 7), the puffs 30 s (was 12), the waves 18 and 27 s (were 6 and 9), the
  boat 90 s (was 40); the boat's sail goes down behind its hull, which closes a gap between them.

In lumap-core the arm in `project/flashing.rs` and the `cycle` in `project/generators.rs` are gone:
**this change no longer touches the shared flash limit**. The cost: a glow no longer falls on a
beat of the song, which the to-do asked for. In the tests: the flash tests written anew, the
lightning's and the wander's changed to the new drawing, the white limit 216 (was 225) with glows at
their height, the six functions given a pointer type.

### The four checks

1. FLASH. A rise is a tenth of full light, per pixel (`flash_tests.rs` measures 64 places and
   allows a quarter of them). Ten is the fastest any generator runs (`FASTEST` in `flashing.rs`,
   and the clamp in `params.rs`), and with no `cycle` a song cannot set the pace.
   - Rain: 5.9 drops a second pass a place at speed 10, each 0.081 of full light at most in a white
     tint, so none is a rise. The water's edge is 0.079, the boat 0.089.
   - Lightning: 0.091 at most on the cloud, all of it, so neither its speed nor `bass` jumping from
     0 to 1 between two pictures can make it a rise. It is also slow: at speed 10, 0.83 glows a
     second, each risen over 0.2 s.
   - The sun and the rainbow come out once in a round, over 1.2 s and 0.8 s at speed 10.
   - The cloud and its face are brighter and move. This part is counted, not proved: the
     script finds 2 a second at most in any one pixel at speed 10, over whole rounds at 256 by 256,
     341 by 192 and 181 by 362 (and 512 by 128 and 192 by 192 before the boat was dimmed), with
     loud and with alternating music. The limit is 3, and it is for a quarter of the picture.
   - Small pictures hide the face. A first set of numbers passed at 64 by 64 and rose 4 times at 192
     by 192; the test therefore draws the riskiest parts of a round at 192 and more.
2. WHITE. No colour part passes 0.84; lights that cross take the brighter, never the sum. The
   script's brightest is 203 of 255 in a white tint (149 at the height of a glow), and at least two
   thirds of the picture is black.
3. EASING. It comes up over two seconds from a third of its light. Every part of the round has the
   same value at 0 and 180 s; the drift, waves, drops and glows run on across the seam (180 is 15
   glows). A drop let go before the seam reads the storm of its own time, which is full on both sides.
4. LOOPS. The tests that go over every look or kind were read against it: pinned counts and the
   music list are right, no `cycle` agrees with `looks_tests.rs`, and the module list in
   `generator/looks.rs` came with `crew5/base` (this change does not edit it).

### Read as a compiler

`g.size` is private to `generator`, and its descendants see it. `&Arc<Frame>` no longer goes to a
closure. A build is most likely to reject: the array of three closures typed as `fn` pointers, or a
pedantic lint in the tests.

### Risks left

- How long the flash test takes is not known: some 1400 frames, the largest 341 by 192.
- Start again (`/source/<id>/restart`) sent many times a second over OSC dims any look to its first
  picture each time. It is so for every generator and not changed here; the output limiter is the cure.
- At speed 1 the cloud is calmer, and the rain, the boat and the lightning darker, than the writer drew
  them. Look at all of them on a wall.

Verdict: `ready for the proving lane`, once a third agent has read the changes above.

## Last reading

Verdict: `READY for the proving lane`. No fault in behaviour was found, and nothing but this section
was changed. Read 2026-12-22 by a third agent. Still not built, not run: the numbers below are from
a throwaway C copy of the formulas, written anew from the Rust (dither and rounding to bytes
included). It is not the Rust, and it proves nothing about compiling.

1. **As a compiler.** Nothing found. The six functions and the three closures have `fn` pointer types
   and no closure captures (`RATE` is a constant). `size` is visible to a module below `generator`.
   Nothing is unused now that the arm and the cycle are gone. The pins agree: 64 kinds, 60 looks,
   the list of looks that move with the music. rustfmt is content.
2. **Under a tenth, in every tint and where lights cross.** In a white tint the rain, the water and the
   boat drawn together give 0.091 at most in any pixel, over a whole round at five shapes. Rain
   takes the brighter, never the sum, stops above the highest wave, and starts below the cloud's
   underside. The water and the boat are laid over what is there. The glow is the one light that is
   added, to the cloud alone: 0.085 at most as drawn, 0.091 at full strength; there is no rain
   under it. A tint only scales the parts down, so white is the worst.
3. **The cloud and its face: 2 rises a second at most, everywhere counted, never 3.** Counted per
   pixel at speed 10 and -10 with the bass steady, falling with a fast beat, jumping every picture,
   and jumping a few times a second: whole rounds at 384 by 384, 512 by 288 and 480 by 960 (some at
   60 pictures a second and in later rounds), three rounds at 512 by 128, two at 128 by 512, and
   short spans at 960 by 540 and at 1024 by 1024 (only the first 30 s of the round). 480 by 960 is the
   largest counted for a whole round; larger is unproved. The app does not draw it larger:
   `size_for` gives about 65,000 pixels, from 256 by 256 to 512 by 128. This is a count, not a proof.
4. **The first picture is dim.** A third of the drawn value is a tenth of the light: 0.028 at the
   brightest place, so the cut from black is no flash. The rise after it is one. Start again from a
   bright moment is one fall, then that one rise. Sent many times a second at a high speed it can
   still flash, as said under Risks left.
5. **The tests.** They can fail: the flash test wants at least one rise and at most two, and the copy
   gives 2 at all five of its sizes; the counter is shown a flicker it must see. The other limits hold
   in the copy too (brightest 204 against 216, at least 0.66 black against 0.5, the seam, the water).
   The white limit is tighter than it was. The old limit of three rises is now two. The flash
   test draws 1440 pictures; `lumap-sources` is built at level 1 for tests, so about 10 s is
   expected and over 30 s is unlikely. That is an estimate, not a measurement.
6. **The words are true.** That the lightning is not on a beat, and why, is in the to-do under "What is
   left" and above under Second reading; it is a choice, not work left. Two small things above are
   out of date: "at most 0.87 of full light" is now 0.80, and the `&Arc<Frame>` closure under "Least
   sure of" is gone.
