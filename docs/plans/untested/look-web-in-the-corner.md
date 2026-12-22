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
- `crates/lumap-core/src/looks_tests.rs`: the count (60) and the list of looks that move with
  the music. `crates/lumap-core/src/project/tests.rs`: the count of kinds (64).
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
- `the_music_makes_the_threads_glow_too_faintly_to_flash`
- `no_pixel_brightens_more_than_three_times_a_second_at_the_fastest_speed`

`cargo nextest run -p lumap-app the_web_in_the_corner_goes_on_the_chosen_surface`

- `the_web_in_the_corner_goes_on_the_chosen_surface_and_one_undo_takes_it_off`

Registration: `cargo nextest run -p lumap-core looks dial_tests project::tests`

### The four safety checks

1. **No more than three rises a second.** Everything bright moves by the look's clock alone. The
   finished web sways at 0.07 a second, 0.7 at speed 10; a pixel near where a spoke meets a turn
   can be lit four times in one sway, so 2.8 a second. It does not sway while it is spun. By the
   paths and times in `steps`, the spider's body passes no place more than twice in ten seconds
   of the clock. Its legs do pass quickly, and the music's glow does follow each beat, up to 3.25
   a second at the ear's 195 BPM: both are held at `FAINT` (0.33), which is 0.089 of full light,
   under the tenth that `flash_tests.rs` counts as a flash. So a pixel does get slightly lighter
   more than three times a second there; it never flashes. The whole web is also under an eighth
   of a square picture, and that test needs a quarter.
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
     opaque, drawn through `Canvas::shade` so it keeps the tint and alpha; quiet music adds zero.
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
- Move with the music on, with a song: a faint glow round the threads follows the beat.

## To check on the real rig

- The threads read as lines, not fog, at 3 m on a door or a frame, and meet its real edges.
- The spider's dim legs can be seen at all.
- At speed 10 with loud music nothing feels like a flicker.

## Least sure of

- The no-more-than-three-rises argument was worked out on paper. If that test fails, slow
  `SWAYS` or lengthen the step it names; do not loosen the test.
- That test draws about 350 pictures at 192 pixels; it may be slow without optimisation.
- Slice patterns: `if let [.., from, to] = gone.as_slice()` and
  `if let ([_, hanging @ .., _], true) = (thread.as_slice(), dew > 0.0)`.
- `fn web` has a local called `web` that hides it; legal, but a lint could object.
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
  a beat or more, and the ear follows up to 195 BPM, over three a second. They glow faintly.
- "On the bass the spider runs to the middle": not done. The bass level can fall to nothing in
  one frame (a gap in the sound), which would make it jump. It goes on its own, every 40 s.
- "It starts empty": a look runs on the show's clock, so one put on a surface later begins part
  way through. Start again begins it from nothing.

## Left on the to-do

- **The dew is drawn and tested, but not reachable**: a look in `library/` is not told the hour.
  To connect it, in `generator/helpers.rs`, `render_tuned`, above the arm for any dial:
  `(GeneratorKind::WebInTheCorner, Tuning { dial, hour: Some(_) }) => library::web_in_the_corner::web(t, Canvas::new(width, height), color, pulse, dial, tuning.hour),`
  with `pub(super) mod web_in_the_corner;` in `library/mod.rs`, `pub(in crate::generator) fn web`,
  and the kind in `knows_the_hour`.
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
