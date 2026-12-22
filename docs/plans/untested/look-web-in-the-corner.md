# Web in the corner

Written 2026-12-22 by reading. Not built, not run, not looked at.

## Files changed

- `crates/lumap-sources/src/generator/library/web_in_the_corner.rs` (new): the drawing.
- `crates/lumap-sources/src/generator/library/web_in_the_corner_tests.rs` (new): its tests.
- `crates/lumap-sources/src/generator/library/mod.rs`: one `mod`, one arm in
  `render` and one in `render_dialled`, whose placeholder body becomes a `match`.
- `crates/lumap-core/src/project/source_types.rs`: `GeneratorKind::WebInTheCorner`, last.
- `crates/lumap-core/src/project/generators.rs`: `ALL` (64), category Nature, label, the
  dial (who spins) and `has_beginning` (Start again: the web takes two minutes to spin).
- `crates/lumap-core/src/looks.rs`: the `Look`, at the end of the Nature group.
- `crates/lumap-core/src/looks_tests.rs`: the count (60). `crates/lumap-core/src/project/tests.rs`: the count of kinds (64).
- `crates/lumap-core/src/project/dial_tests.rs`: this kind in the list of looks with a dial.
- `crates/lumap-app/src/editor/ui_tests/looks_tests.rs`: one new test.

No `SCHEMA_VERSION` bump: `GeneratorKind` is a plain serde enum written in snake case
(`web_in_the_corner`), and no old file can hold the new name. An older lumap cannot read a show
that uses it, as with every look added before.

## Tests written

`cargo nextest run -p lumap-sources generator::library::web_in_the_corner`

- `it_draws_on_any_shape_mostly_black_and_never_near_white` (10 s, 60 s, done, done with dew)
- `the_same_time_draws_the_same_picture_and_the_web_grows`
- `threads_go_from_edge_to_edge_and_never_ahead_of_the_spider`
- `a_place_ahead_of_the_spider_is_black_until_it_has_been_there`
- `it_fades_after_ten_minutes_and_the_next_corner_gets_one`
- `finished_it_sways_and_the_spider_comes_out_to_look`
- `the_dial_swaps_the_spider_for_a_bead_of_light`
- `dew_gathers_before_sunrise_and_only_then`
- `the_music_changes_nothing_since_a_beat_would_be_a_step`
- `no_pixel_brightens_more_than_three_times_a_second_at_the_fastest_speed`

`cargo nextest run -p lumap-app the_web_in_the_corner_goes_on_the_chosen_surface`

- `the_web_in_the_corner_goes_on_the_chosen_surface_and_one_undo_takes_it_off`

Registration: `cargo nextest run -p lumap-core looks dial_tests project::tests`

### The four safety checks

1. **No more than three rises a second.** Everything bright moves by the look's clock alone. The
   finished web sways at 0.07 a second, 0.7 at speed 10; a pixel near where a spoke meets a turn
   can be lit four times in one sway, so 2.8 a second. It does not sway while it is spun. By the
   paths and times in `steps`, the spider's body passes no place more than twice in ten seconds
   of the clock. Its legs do pass quickly: they are held at `FAINT` (0.33), which is 0.09 of full
   light, under the tenth that `flash_tests.rs` counts as a flash. The music changes nothing. The
   whole web is also under an eighth of a square picture, and that test needs a quarter.
2. **Not white.** `BRIGHTEST` is 0.8 and overlaps take the brighter, never the sum. Asserted at
   205 of 255 at most, with over 0.8 of the picture black.
3. **Eased.** The spider walks in from outside the picture, threads grow behind it, and the web
   fades over six seconds to black, four seconds before the next begins. Nothing comes round at
   12 s or 20 s, the seams `no_look_jumps_where_its_loop_comes_round` looks at.
4. **The tests over every look**, read, and why each should pass:
   - `looks_tests.rs`: unique name, has a look, label equals name, plain `source_id`.
   - `dial_tests.rs`: its list of dials names this one; the label is ASCII, the default 0.
   - `project/tests.rs`: the count, unique labels.
   - `flash_tests.rs`: above.
   - `wall_tests.rs`: the seams, and the native size stays square.
   - `generator/mod.rs`: pure function, moves between 1.25 s and 2.3 s (the first anchor grows),
     opaque, drawn through `Canvas::shade` so it keeps the tint and alpha.
     The cost test should pass: about 150 short lines, each touching only the pixels round it.
   - `helpers_tests.rs`: told nothing, or the dial at its default, it is the same drawing as
     `render_live`: `draw` treats no dial and 0 alike.
   - `generator/looks.rs`: it is Nature, and `library::render` draws it.
   - `parity_all_content.rs`: goes over `LOOKS` and checks the size of what is drawn.
   - `ui_tests/looks_tests.rs`: names its looks, does not loop; the new test covers this one.

## To check by hand in the app

- Library, Nature, "Web in the corner": the tile exists, one click puts it on a surface, Undo
  takes it off. The tile is black or nearly so at first (see "Left on the to-do").
- The look's settings: "Who spins" at 1 shows a bead of light and no spider.
- Start again begins the web from an empty corner. Set speed to 10 to see a whole web in 12 s.
- Look at the spider while it walks and turns: it turns at once, not smoothly.
- Between about 3:30 and 8:30 with the sun up at 6, beads of dew hang on the web and glint.

## To check on the real rig

- The threads read as lines, not fog, at 3 m on a door or a frame, and meet its real edges.
- The spider's dim legs can be seen at all.
- At speed 10 nothing feels like a flicker.

## Least sure of

- The no-more-than-three-rises argument was worked out on paper. If that test fails, slow
  `SWAYS` or lengthen the step it names; do not loosen the test.
- That test draws about 390 pictures at 256 pixels (this crate's tests are built with
  `opt-level = 1`).
- Slice patterns: `if let [.., from, to] = gone.as_slice()` and
  `if let ([_, hanging @ .., _], true) = (thread.as_slice(), dew > 0.0)`.
- On a very narrow surface (short side under about 190 pixels) neighbouring threads can just
  touch each other's pixels as they sway, faintly.
- The dial is a slider from 0 to 1 in whole steps: its name has to say what each end is.
- The leg-counting threshold in the dial test is an estimate.
- The app test assumes the tile's label is the look's name and unique, as "Night windows" is.
- Not used, on purpose: the baked `Timed` layer the to-do names. It cannot move, and this web
  sways, so the few lines are drawn each frame instead.

### Claims in the to-do that are not so

- "The automatic show already keeps it off [soft surfaces] through `thin()`": `thin()` lists
  kinds by name and this one is not in it. No scene of the automatic show uses this look, so
  nothing is wrong today; a scene that does must add `| GeneratorKind::WebInTheCorner` there.
- "By hand the threads are widened instead": nothing tells a generator how soft a surface is.
- "Threads shake with `beat_hit`": not done. A thread moved on every beat lights its pixels once
  a beat or more, and the ear follows up to 195 BPM, over three a second.
- "On the bass the spider runs to the middle": not done. The bass level can fall to nothing in
  one frame (a gap in the sound), which would make it jump. It goes on its own, every 40 s.
- "It starts empty": a look runs on the show's clock, so one put on a surface later begins part
  way through. Start again begins it from nothing.

## Left on the to-do

- **An answer to the music.** There is none (see "Second reading"): the look's "Move with the
  music" box is off and does nothing when ticked. One needs a level that is eased before the look
  is told it.
- The Library's tile (`look_preview` in `panels/steps/content_previews.rs`) and the guide's still
  (`render_look_previews` in `generator/looks.rs`, at 0.7, 2.3 and 4.1 s) should show a finished
  web: draw this kind 150 s further on.
- Search words in `looks/occasions.rs`: "Web in the corner" suits the Halloween line. It is found
  by "web", "spider" and "corner" from its name and blurb already.
- The generated reference that counts the kinds (`cargo xtask docs`), the changelog and the
  counts in the README and the site; the measured cost from `generator_costs`; a try-out card.
- "The Weaver" (real corners of the room, a shadow tears the web, it is mended) as its own to-do.

## Line for the looks page

**Web in the corner**: a spider spins a web across one corner of the surface, thread by thread
over two minutes; it sways there for a while, then fades, and the next corner gets one.

## Second reading

2026-12-22, by an agent who did not write the look. Read only: not built, not run. Where it
differs from the text above, this section is right (the parts above that it made false were
corrected).

Checked: every line of the diff against the source, as a compiler and as an engineer; the bodies
of the tests that loop over every look; the pulse the session makes (`lumap-session/src/pulse.rs`).

Changed:

- `library/web_in_the_corner.rs`: **the glow the music put round the threads is gone.** It
  followed `beat_hit`, which goes from almost 0 to 1 in one frame on every beat. `bass` is no
  way out: it is zeroed while the sound is under 0.01 and comes back whole in one frame, and with a
  listened song it is one level a bar. A look that keeps nothing between frames cannot ease that.
- `looks.rs`: `audio_reactive: false`, so `looks_tests.rs` has its old list of dancing looks back.
- `looks.rs`: the blurb says that a spider walks in, and that "Who spins" at 1 gives a bead of
  light and no spider.
- **The dew is reachable**: an arm in `library::render_told`, and the kind in `knows_the_hour`,
  which is read in one place (`GeneratorSource::frame`, to hand the hour on). `fn web` became
  `draw`, with the hour as its last argument.
- Tests: the music changes nothing; the dew through `GeneratorSource::set_hour`; the per-pixel
  flash test now draws at 256 as a show does (at 192 the breeze moves a thread by fewer pixels, so
  it was the easier case), asks `safe_speed` for the top speed (10), takes in the longest turns and
  the walk home, and does the finished web a second time with dew. About 390 pictures.
  `dial_tests.rs` asserts the beginning and the hour.

The four checks:

1. **Flash**: the per-pixel test counts a rise as `flash_tests.rs` does (a tenth of full light up
   from the last low, after a tenth down), for each pixel and not for a quarter of the picture. At
   speed 10 the breeze goes there and back 0.7 times a second and moves a thread at most about 4
   pixels in all, too few to cross two threads and return within a second. Legs: 85 of 255 at most
   is 0.091 of full light, from black. Dew glints at the breeze's pace.
2. **White**: `BRIGHTEST` 0.8, the brightest wins and nothing adds up; asserted at 205 of 255, over
   0.8 of the picture black.
3. **Easing**: it walks in from outside, threads grow, dew gathers over two hours, it fades in six
   seconds (0.6 at speed 10) and is black for four before the next. A drop of dew on a thread being
   spun appears under the spider. The dial changes the spider for the bead at once: a spot 3 % of
   the short side wide, and only when a hand moves it.
4. **Loops**: `told_nothing...`, `a_dial_at_its_default...`, the tint, seam, cost, label, count and
   `ALL` tests were read against it, and nothing was found that it should fail.

A build is most likely to reject: the patterns `[.., from, to]` and
`([_, hanging @ .., _], true)` (both read as right: the slices are references, so the names are
too), or a lint on the unnamed `_: AudioPulse` in `draw`. It stays so that `pulse` is used in
`library/mod.rs` whichever looks are merged.

Verdict: ready for the proving lane.
