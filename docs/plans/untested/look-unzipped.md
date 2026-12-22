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
- `crates/lumap-core/src/project/flashing.rs`: its rate, 0.375 (see Safety), and one assert.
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
- `no_place_brightens_more_than_three_times_a_second_at_any_speed`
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

1. **At most three brightenings a second, anywhere.** An opening edge takes a place from cloth down
   into the dark and then up into the light: one rise. A bright pull and bright parted teeth added
   rises of their own (the first numpy version had places that rose five times), so the pull is
   dark steel and parted teeth are in shade. Sticking adds at most two. In numpy no pixel rose by a
   tenth of full light (relative luminance, as `flash_tests.rs` measures) more than three times in
   any second at speeds 2 to 10, on eight shapes, with a beat every third of a second, with sky or
   gold and three tints. The rate in `flashing.rs` (the hold every kind already goes through, not a
   limiter of its own) draws it no faster than speed 8, and gives a round on a song at least 8
   beats; without it a round of a quarter beat could be asked for over OSC.
   Counting one colour part's byte instead of luminance, numpy found up to five steps of a tenth in
   a second in a few pixels: brass, dark and sky differ in red. Those are changes of colour.
2. **Nothing white.** The brightest part of any colour is 0.86 x 1.06 = 0.912 (233), under a white
   tint and a beat. Open, the sky is about two fifths of the picture. Asserted under 240.
3. **Eased.** Every notch is a smooth step, shut at both ends of the round, so there is no jump. The dial
   blends between its three; it is not whole numbers for that reason.
4. **Tests over every look or kind**, read one by one:
   - `looks_tests.rs`: unique name, has a look, label is its name, plain id, not in the list that
     moves with the music (it comes with that off, so `beats_per_cycle` is `None`).
   - `project/dial_tests.rs`: added to the list, first as in `ALL`; default in 0 to 1, ASCII label.
   - `flashing.rs`: held at 8, above the 1.2 asked for; no warning at 1.1; 32 beats is over its 8.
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

## Least sure of

- Nothing was compiled. Likeliest to be refused: `std::array::from_fn` returned from the closure
  given to `Canvas::paint` beside an early `return [0.0; 3]`, and `&mut 0.0` handed to `lay`.
- Test numbers were worked out by hand from the formulas or in numpy: the counts of sky pixels in
  `four_moments_show_...` and the step sizes in `it_opens_sticks_...` have room to spare, but are not measured in Rust.
- `the_same_moment_...` and the "clear" equality want bytes to match exactly between two drawings.
- `library/mod.rs` `render_dialled`: every look with a dial replaces the same placeholder, so the
  lane will meet a small conflict there; keep every arm.
- The rate of 0.375 is a hold chosen from the numpy counts. "A quarter of the picture", as that
  table's words have it, never flashes that often: here it stands for any one place.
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

## Line for the looks page

**Unzipped**: a zip runs down the middle of a denim door, sticks half way, and opens on flat blue daylight, gold, or whatever is beneath it.
