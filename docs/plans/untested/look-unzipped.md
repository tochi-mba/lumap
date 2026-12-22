# look-unzipped: a zip in denim that opens on daylight, on one surface

Written, not built or run. No Rust here has been compiled. The same formulas were tried first in a
throwaway numpy script (not in the repository): the pictures were looked at shut, going, stuck,
open and shutting, on a door and on a wide wall, and the counts of brightenings below come from
it. That says something about the design and nothing about this code.

## Files changed

- `crates/lumap-sources/src/generator/library/unzipped.rs` (new): the drawing.
- `crates/lumap-sources/src/generator/library/unzipped_tests.rs` (new): its tests.
- `crates/lumap-sources/src/generator/library/mod.rs`: the `mod` line, the arm in `render`, and the
  arm in `render_dialled` (the first on this base, so it replaces the placeholder body).
- `crates/lumap-core/src/project/source_types.rs`: `GeneratorKind::Unzipped`, `unzipped` in a file.
  An added variant that no old file holds: no `SCHEMA_VERSION` bump. An older lumap cannot read a
  show that uses it, as with every look added before.
- `crates/lumap-core/src/project/generators.rs`: `ALL` (64), category Illusions, label, dial, cycle.
- `crates/lumap-core/src/project/flashing.rs`: the fewest beats of a round, 16 (the rate of 0.375 it had is gone: see
  Second reading), and two asserts.
- `crates/lumap-core/src/looks.rs`: the look, last of the Illusions group.
- Pinned by tests: `looks_tests.rs` (60 looks), `project/tests.rs` (64 kinds),
  `project/dial_tests.rs` (in the list of looks with a dial, and one new test).
- `crates/lumap-app/src/editor/ui_tests/looks_tests.rs`: one new test.
- `todo/look-unzipped.md`: the note, and the room-wide half taken out into
  `todo/room-fx-the-wall-unzips.md` (new).

No other `match` on `GeneratorKind` lacks a `_` arm: `category` and `label` are the only two.

## Tests written

`cargo nextest run -p lumap-sources generator::library::unzipped`:

- `the_teeth_are_joined_below_the_pull_and_parted_above_it`
- `it_opens_sticks_half_way_backs_up_goes_and_shuts_itself`
- `a_round_is_what_the_look_says_and_comes_back_to_the_same_picture`
- `four_moments_show_a_shut_zip_one_going_one_stuck_and_one_open`
- `it_fills_any_shape_and_runs_along_the_long_side`
- `it_is_never_white_and_most_of_it_is_far_from_bright`
- `the_dial_goes_from_sky_through_gold_to_clear`
- `the_tint_is_the_cloths_and_the_sky_stays_blue`
- `the_same_moment_is_the_same_picture_and_a_beat_only_swells_it`
- `no_place_brightens_more_than_twice_a_second_at_any_speed`
- `a_song_asked_to_run_it_far_too_fast_does_not`
- `dragging_the_dial_from_end_to_end_is_no_flash`

`cargo nextest run -p lumap-core the_zip_has_sky_gold_or_nothing_inside`:

- `the_zip_has_sky_gold_or_nothing_inside`

`cargo nextest run -p lumap-app unzipped_goes_on_the_chosen_surface`:

- `unzipped_goes_on_the_chosen_surface_and_one_undo_takes_it_away`

Shared tests it meets: `cargo nextest run -p lumap-core looks project::`,
`cargo nextest run -p lumap-sources generator::`,
`cargo nextest run -p lumap-render --test parity_all_content`.

### The four safety checks

1. **At most three brightenings a second, anywhere.** Redrawn by the second reader: at most two, at
   every speed, with no hold. The argument and the numbers are under Second reading.
2. **Nothing white.** The brightest part of any colour is 0.86 x 1.04 = 0.894 (228), under a white
   tint and a beat. Open, the sky is about two fifths of the picture. Asserted under 240.
3. **Eased.** Every notch is a smooth step, shut at both ends of the round, so there is no jump. The dial
   blends between its three; it is not whole numbers for that reason.
4. **Tests over every look or kind**, read one by one:
   - `looks_tests.rs`: unique name, has a look, label is its name, plain id, not in the list that
     moves with the music (it comes with that off, so `beats_per_cycle` is `None`).
   - `project/dial_tests.rs`: added to the list, first as in `ALL`; default in 0 to 1, ASCII label.
   - `flashing.rs`: no rate of its own, so no warning at any speed; 32 beats is over its 16.
   - `flash_tests.rs`: one opening and one shutting in any two seconds at the fastest.
   - `wall_tests.rs`: at 12 s it has just begun to shut, at 20 s it has just shut, both smooth;
     256 square when nothing says where it is shown.
   - `generator/mod.rs`: opaque with the sky inside, animates between 1.25 and 2.3 s, nothing red
     under a tint with no red, a quiet pulse draws what `render_sized` does, any shape.
   - `helpers_tests.rs`: the dial at its default (sky) is the look with no dial.
   - `illusions.rs`, `looks.rs`: drawn through the Library's folder, and bright enough.
   - `parity_all_content.rs`: shut at 0 s, so opaque and not blank.
   - The app's `looks_tests.rs` loops over nothing; the new test there is this look's.

## To check by hand in the app

- Put it on a door-shaped surface: shut, down in eight seconds with a stop half way where the tab
  wags, open for under three seconds, shut again in eight. On a wide surface it runs sideways.
- Drag *Inside* slowly: sky, gold, clear, with no cut. Clear on a surface with nothing beneath is
  black; put two surfaces in one place and the lower one shows through.
- Tint it red, then white: the cloth changes, the sky and the brass do not.
- With a song playing, turn on *Keep the song's beat*: one notch a beat.

## To check on the real rig

- On a door from three metres: do the teeth read as teeth, and the dark pull as a pull?
- Whether the parted flaps read as rolled edges, from the side of the room too.
- Whether the denim is bright enough to be seen on dark wood.
- For the owner's eye, as it is not what the to-do asked for (one flat field of light): while the zip
  runs, the light is dim just behind the pull and full further up, and it is even all the way down only
  once the zip stands open. Does that look like daylight behind cloth, or like a zip on a dark room?

## Least sure of

- Nothing was compiled. Likeliest to be refused: `std::array::from_fn` returned from the closure
  given to `Canvas::paint` beside an early `return [0.0; 3]`, and `&mut 0.0` handed to `lay`.
- Test numbers were worked out by hand from the formulas or in numpy: the counts of sky pixels in
  `four_moments_show_...` and the step sizes in `it_opens_sticks_...` have room to spare, but are not measured in Rust.
- `the_same_moment_...` and the "clear" equality want bytes to match exactly between two drawings.
- `library/mod.rs` `render_dialled`: every look with a dial replaces the same placeholder, so the
  lane will meet a small conflict there; keep every arm.
- The alpha is written after `Canvas::paint`, as `Canvas` has one alpha for the whole picture. The
  graphics card's drawing of a partly clear look against the reference is not covered by a test.
- Frame time is not measured. An exponential once a row; a pixel takes a sine and a few smooth steps.
- `cover`, `smoothstep` and `Canvas` were enough: no helper was copied from another look.

## Left on the to-do

- **One notch a beat is under *Keep the song's beat*, not *Move with the music*.** A look is told
  how loud it is and how far through a beat, never which beat, so *Move with the music* can only
  swell the light here. The beat count reaches a look through `GeneratorKind::cycle` and that switch.
- Double-sized teeth on a soft projector: a look is told its surface's shape and nothing about
  `blur_px`. The teeth are 4 % of the short side, and never under four pixels.
- The Library tile and the guide's still run on the clock (0.7, 2.3 and 4.1 s for the still), so
  they are half open only some of the time.
- Words for `looks/occasions.rs`: none added, as it suits no evening named there. "zip" and "door"
  find it by its description.
- The dial's hover is the same for every look and says only its OSC address: that clear shows black
  over nothing would need `source_settings.rs`. Speed limits of its own (0.3 to 2): one slider serves all.
- A `tryout/` card, docs, changelog, the time a frame takes.

False or out of date in the to-do: *Move with the music* pulling a notch a beat, teeth doubled where
the projector is soft, and the dial's hover saying what clear does (all above); the setting is
called "Animation speed", not "Speed"; `generator/mod.rs` is 944 lines now.

## Lines the lane must add

- `docs/terms.json`: `{"name": "Unzipped", "also": [], "how": "N", "goes_to": "design/looks.md#scenes-and-illusions", "group": "Looks", "says": "A look. A zip runs down the middle and daylight comes out. Best on a door or a tall panel."},`
- Dial label: "Inside: 0 sky, 1 gold, 2 clear".
- Counts: one more look, one more generator (`xtask/src/docs.rs` compares the docs with both).
- `crates/lumap-core/src/project/flashing.rs`: *Hand in the door* edits the same first line of
  `fewest_beats_per_cycle`, its comment and the same asserts. Keep both arms: `Unzipped` 16.0 and
  `HandInTheDoor` 8.0, both kinds named in the comment, all four asserts.

## Line for the looks page

**Unzipped**: a zip runs down the middle of a denim door, sticks half way, and opens on flat blue daylight, gold, or whatever is beneath it.

## Second reading

By an agent that did not write it. Read, not built or run. `rustfmt --check` and
`scripts/todo.py check` pass. The numbers are from a new C copy of the drawing (dither, bytes and
alpha as in the Rust), not from the Rust; its pictures were looked at, shut to open.

**What was wrong.** As written, a place rose by a tenth of full light **3** times a second at speed
10 with nothing touched, and **4** with a beat at 13 or with the dial dragged. The table's hold at speed
8 was what kept it to 3. Three causes: the sides closed again and reopened when the pull backed up;
the swinging tab covered and uncovered bright teeth and cloth; the roll of the cloth was brighter
than the cloth. The rate of 0.375 was not true in the table's own terms (a quarter of the picture),
and the warning and the project check would have printed it.

**Changed, in `unzipped.rs`:**
- While it is stuck only the pull moves (`Zip::pull`); the sides stay parted as they were
  (`Zip::parted`). It backs up by 0.05 of the short side, not 0.1.
- Daylight comes up behind the pull over 0.55 of the short side (`REACH_IN`, `Zip::days`), from a
  fifth of itself (`DUSK`), so the pull backs up over what is dark already. While the zip stands open
  it is even all the way down (`flood`). The dial's clear comes up the same way.
- The pull shades the joined teeth to just past its tab (`SHADE`), the dark tape is wider than the
  tab swings (`TAPE` 0.05 to 0.065), and `CREST` 0.55 to 0.5, `STEEL` and `SHOULDER` a little less.
- `SWELL` 0.06 to 0.04: at 0.06 the blue of the sky alone passed a tenth on each beat.
- The second pass for clear skips pixels well on the cloth.

**Changed elsewhere:** `flashing.rs` has no rate for it; `fewest_beats_per_cycle` says 16, half its own
32. Tests: at most 2, not 3; at speeds 5, 10 and -10, with sky, gold, and clear over white; the dial
in twenty steps a second. `it_fills_any_shape_...` looks at the stuck moment, as on a square the
light at the top is not all up at the earlier one. The drag's limit for one step of the whole picture is 0.05, not 0.03:
twenty steps a second are three times as big as the sixty it was measured with.

**The four checks**
1. FLASH. Opening, a place goes bright tooth, shaded tooth, dark metal, light: one rise. Shutting is
   that backwards: one more. Counted per pixel at 60 pictures a second on 48x48, 36x72, 120x20 and
   64x36, at speeds 10, -10 and 5, sky, gold and clear (over black and over white), with no music
   and with a beat that is any value in any picture: **2** at the worst place, and still 2 counting
   rises of 0.08; counting red, green or blue alone it is 2 as well. The seam is in those spans.
   A round of 16 beats at 300 a minute is speed 6.7, under the 10 counted. A seek in the song cuts
   to another moment once: one rise.
   The dial from end to end in twenty steps in a second: 1 rise at speed 1, 2 there and back, 2 at
   speed 6. At speed 10 with the dial dragged to and fro it is 3 at some places, the limit; the
   dial's own rise comes on top of the zip's two. The whole picture moves by at most 0.044 a step, a
   place by at most 0.10 over black and 0.20 over a white picture beneath, always one way.
2. WHITE. 0.86 x 1.04 = 0.894 of full in one part, 228 of 255, under a white tint; the palest pixel's
   lowest part is under 170. Fully open, the light is about 43 % of a door, 41 % of a 16:9 wall, 29 %
   of a square and 58 % of a shelf 400x40. The mean light of a door goes from 0.20 shut to 0.25 open
   under a white tint, so it is no burst of light. What lies beneath a clear zip is its own to answer for.
3. EASING. Each notch and the light behind the pull are smooth steps; it is shut at both ends of its
   round, and `flood` is gone there.
4. LOOPS. Opaque at 1.25 s: it starts to open at 1.33 s and a shut zip has no gap at all, for every
   value of the dial (`the_dial_goes_...` compares sky and clear while shut). No red under a tint
   without red. The frame at 0 s is all cloth. 60 looks, 64 kinds, the list of dials in `ALL`'s
   order: read, and they agree. No `match` lacks an arm.

**Clear.** The alpha is straight: the drawing divides the colour by how much of the pixel there is,
and `software.rs` and `surface.wgsl` multiply it back. Where alpha is 0 the colour is black, so
reading between two pixels can only darken the edge, which is dark already: no bright fringe.
No test asks the graphics card for it.

**Compiler doubts.** `Canvas::paint`'s bound gives the closure its return type, so `from_fn` after an
early return is inferred; `&mut 0.0` is legal and no pedantic lint names it. Likeliest to be
refused now: a type in the rise test's array of tuples (`f64::abs(speed)` is what fixes it).

**Look at:** the light is dim just behind the pull and full further up, no longer one flat field until
the zip stands open. That is the price of the flash count, and reads as the depth of the V.
The to-do asked for flat; on a square the light is full only near the top until then.

More than thirty lines are the second reader's own logic (`days`, `flood`, `parted`, `SHADE`): a
third agent should read them.

Verdict: ready for the proving lane, once that third reading is done.

## Last reading

By a third agent, who wrote none of it. Read, not built or run. The numbers are from another C copy
written from the Rust (dither, bytes, alpha, `SongLock`), and `flash_tests.rs`'s own measure.

**Verdict: PARK.** One fault, for the second reader's lines rest on "at any speed up to 10", and a song
moves the zip faster than that.

**The fault.** When a song's beat becomes known while the look is on the wall (a song starts, *Keep the
song's beat* is ticked, the microphone finds the beat again), `SongLock` slides the look to its place
in the song within one beat, by up to half a round. No other look has so long a round: half of this
one is ten seconds of zip, in a third of a second. A place can then brighten **4** times in a second:
once before the slide, twice as the zip slams, once after. No speed setting is needed. At speed 1, 32
beats a round, a tall door:

| Picture | Song | Rises of a tenth in a second | Pixels over three |
|---|---|---|---|
| 48x96 | 128 a minute | 4 (still 4 counting 0.14) | 0.04 % |
| 48x96 | 174 a minute | 4 (still 4 counting 0.16) | 0.13 % |
| 100x200 | 174 a minute | 4 (still 4 counting 0.16) | 0.12 % |

It is a few pixels, once per slide, and only from some starts (about 1 in 100 at speed 1 and 174, up to
1 % of the pixels on 32x64; at speed 10 before the song, 1 in 13 and up to 7 %). Averaged over an
eighth of the picture each way a place is at 3, and a quarter of the picture at 1, so `flash_tests.rs`
would pass. It is still over "nowhere more than three", and a zip that slams in a third of a second is
not eased. The rate that was removed would not have stopped it: a rate holds the speed, not the slide.

**The failing test to write first**, in `unzipped_tests.rs`:
`a_song_that_starts_while_the_zip_runs_is_no_flash`. A `GeneratorSource` of the kind, speed 1, white,
`with_beats_per_cycle(Some(32.0))`, size (48, 96), 60 pictures a second for 2.5 s from t = 12.0. No song for
the first second; from then `SongPlace { beats: 12.0 + since * 174.0 / 60.0, bpm: 174.0 }`. At most 3 from
`most_rises`; expected 4 as it stands. Then the same over a dozen starts of the look and of the song.
The cure probably belongs in `song_lock.rs` (a slide no faster than some speed), which every look on
the beat shares: not a reader's to choose. `fewest_beats_per_cycle`'s comment, "keeps those apart on any
song", is true only once the look is in step, and wants correcting with it.

**Each check**
1. COMPILER. Nothing found. The rise test's tuples: `f64::abs(speed)` makes the first `f64`, the
   parameters of `dialled` and `light` make the others `f32` and `f64`, the sizes `u32`. `from_fn` after
   the early return takes its type from `Canvas::paint`'s bound. `&mut 0.0` is a temporary. No constant,
   function or import is left unused. The pedantic lints that would mind the casts and short names are
   allowed in `Cargo.toml`.
2. FLASH without a slide. Shapes 1:2, 1:1 and 16:9; white, denim, red and amber tints (gold is the
   dial and the amber tint); sky, gold, clear over black and over white, half clear over white:
   - Speed 1: 1. Speed 5: 2. Speeds 10 and -10: 2, with no beat and with a real one. Confirmed.
   - A beat of any value in any picture: 2, but 3 under an amber tint at -10, which the second
     reading did not try. Counting rises of 0.08 it is 3 at 10, not 2, with a real beat too. All
     within the limit.
   - `flash_tests.rs`'s measure, worst place: 1, 1, 2 and 2.
   - The dial in twenty steps in a second: 2 there and back at speed 1, 2 one way at speed 10, 3 to and
     fro at 10 and at -10. Confirmed, with no margin.
   - Held on a song from the start, 16 beats a round: 2 up to 300 a minute.
3. THE TABLE. True of a steady speed: a place brightens once as it opens and once as it shuts, so three
   in a second needs a whole round in one, and at 10 a round is 2.1 s. Not true of the slide above.
   Nothing here told the lane to keep both arms of `fewest_beats_per_cycle`; it does now.
4. THE DRAG'S LIMIT, 0.03 to 0.05: truthful, not weakened. The same bound for a step three times as big
   would be 0.09. The old drag, a step a picture, moves this drawing by 0.012; the new one by 0.034, and
   0.046 at the worst of any shape or speed tried. The count beside it went from 3 to 2.
5. THE LIGHT BEHIND THE PULL was under "Look at" only. It is now under "To check on the real rig".
6. SEAM: the pictures just before, at and just after it are the same bytes. FIRST FRAME: lit cloth, mean
   light 0.20 under white. BRIGHTEST BYTE: 229, not 228 (the dither adds one); the test's 240 holds.
   CLEAR: the colour is never brighter than what it is painted, so no bright fringe; the alpha is
   straight, 128 half way and 0 at the end, and the cloth keeps 255.

The other tests of the file were worked through in the copy with their own numbers and would pass.
