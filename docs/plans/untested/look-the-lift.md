# look-the-lift: "The lift"

Written, not built or run: no cargo command has been run on it. The geometry, the timing and the
colours were tried in a throwaway Python copy (not in the repository) at 180x360, 256x256,
341x192 and 96x96, with the scene photographs standing in for the live scenes; the Rust was
only formatted.

## Files changed

- `crates/lumap-sources/src/generator/library/the_lift.rs`: the look (new).
- `crates/lumap-sources/src/generator/library/the_lift_tests.rs`: its tests (new).
- `crates/lumap-sources/src/generator/library/mod.rs`: the `mod` line and the arm.
- `crates/lumap-core/src/project/source_types.rs`: `GeneratorKind::TheLift` (`the_lift` in a file).
  No `SCHEMA_VERSION` bump: an old file never contains it and nothing else changes shape.
- `crates/lumap-core/src/project/generators.rs`: `ALL` (64), category Facade, label. Not Scenes:
  the tests there require every scene to be drawn by `scenes.rs`.
- `crates/lumap-core/src/looks.rs`: the look, last of the Facade group.
- `crates/lumap-core/src/looks_tests.rs`: 59 becomes 60. `crates/lumap-core/src/project/tests.rs`: 63 kinds become 64.

No other exhaustive `match` on `GeneratorKind` was found: the rest have a `_` arm.

`the_look_generators_render_and_the_first_batch_kinds_do_not` (`generator/looks.rs`) counts the
`library` folder since `crew5/base` was merged into this branch.

## Tests written

All run with `cargo nextest run -p lumap-sources generator::library::the_lift`:

- `it_starts_shut_and_opens_every_30_to_60_seconds`
- `every_floor_comes_up_within_one_round_and_never_twice_running`
- `the_real_source_opens_on_five_different_pictures_in_a_round`
- `shut_the_halves_meet_with_no_gap`
- `shut_half_open_and_open_are_three_pictures`
- `the_stranger_is_dark_against_the_hall_and_presses_the_button`
- `nothing_is_white_and_no_large_part_is_bright`
- `it_is_the_same_picture_twice_lights_every_shape_and_leaves_its_corners_black`
- `nothing_jumps_where_one_part_of_a_stop_ends_and_the_next_begins`
- `at_speed_ten_no_place_gets_brighter_more_than_three_times_a_second`

Changed counts: `cargo nextest run -p lumap-core the_docs_count_the_looks_right source_transport_params`.

Existing tests that loop over looks or kinds, and why it should pass:

| Test | Why |
|---|---|
| `looks_tests.rs`: unique names, every kind has a look, label is the look's name, source id | registered once, same name in both |
| `the_party_looks_...`, `the_best_twelve_...` | off the music, not in `BEST` |
| `dial_tests.rs`: `only_some_looks_have_a_dial...` | it has no dial (see below) |
| `project/tests.rs`: labels unique; `flashing.rs`: held at three a second | the label is new; no rate of its own is claimed |
| `flash_tests.rs`: `no_generator_flashes_more_than_three_times_a_second_at_any_speed` | the metal's grain and sheen do not move with the doors, a half only gets lighter away from its edge, the scene runs at a twentieth of its speed: one rise as the doors part, one as they shut |
| `wall_tests.rs`: `no_look_jumps_where_its_loop_comes_round` | no loop; at 12.0 s the doors have just come to rest and at 20 s they stand open |
| `wall_tests.rs`: `a_scene_from_a_tall_photograph_is_drawn_tall` | its own size is 256x256 |
| `generator/mod.rs`: deterministic, animates, tint and alpha, cost, silence, size | worked out from the time only; the needle moves between 1.25 and 2.3 s (Python copy: 11 pixels of a 32x32 picture change); drawn through `Canvas::paint` |
| `generator/looks.rs`: `the_look_generators_render...` | the test counts `library/` now |
| `parity_all_content.rs`: `all_45_looks_render_end_to_end...` | shut doors light most of the picture |
| app `ui_tests/looks_tests.rs` | loops over no look; nothing to meet |

People-safety: rises are held as above and by the last test in the list. Nothing passes 0.92 of
full light (`MOST`), asserted at 236 of 255 with loud music as well. Doors, light, needle and
button are all eased. The clock never loops. With "Move with the music" on, only the idle lamps
lift a little, with the slow swell (`bass`), never with the beat.

## To check by hand in the app

- Design, Library, Looks: the tile "The lift" shows, reads at tile size, and one press puts it
  on the chosen surface; one undo takes it away.
- At speed 1 the first stop begins at 5.8 s and the doors begin to part at 9.6 s. The first
  stranger comes about 4 min 44 s in (set the speed to 10 to see it in half a minute).
- Renders at a door, a square and a shelf shape, shut, half open and open.
- A release build: 600 frames at 960x540, the median, the worst and the first; then a minute
  with Wall Sim and no `frame.slow` line. Time it while the doors are open, on the paper forest
  above all: the cost test in `generator/mod.rs` looks between 1 and 2.5 s, when they are shut.

## To check on the real rig

- On a real door: the metal does not look grey and flat, and the crack reads from the sofa.
- Whether the picture behind the doors holds from the side for 12 seconds.
- Whether the stranger startles anyone more than they enjoy.
- A wide wall: the goods lift shows a band of a tall picture, a little soft.

## Least sure of

- The cost while open: one scene at its own 256x456 plus this look's own pixels. Not measured.
- `at_speed_ten_no_place_gets_brighter...` counts rises of a twentieth in small places; its
  limit was reasoned, never measured. If it fails, look at the place before loosening it.
- `apart(..) > 5.0` between two floors and the brightness thresholds (20, 25, 52, 90) come from
  arithmetic and the Python copy, not from the Rust.
- The live scenes at a twentieth of their speed: rain and cranes hang almost still. Meant to be
  dreamlike; it may read as stuck. `SLOW` is the one number to change, and the flash argument
  leans on it.
- Clippy: `Behind::at` matches with a guard on `_` first; `Floor`, `Place` and `Stranger` are
  each used as a type and as a variant name.
- **The scenes' pictures may be withdrawn.** All four are AI imports whose provider and licence
  were never verified (`assets/scenes/SOURCES.md`), and the owner's decision D4 (keep, or redraw
  in code) is still open. The lift adds no art, but it is nothing without theirs: if they go and
  are not redrawn, four of its five floors go with them. If they are redrawn in code it draws
  the new ones, and the flash argument for what is behind the doors has to be read again.

## Left on the to-do

- **The dial, "Seconds between stops".** A dial reaches a look only through `render_tuned` in
  `generator/helpers.rs`, which writers may not touch, and `dial_tests.rs` pins the list of dials.
  It needs an arm there, `(GeneratorKind::TheLift, Tuning { dial: Some(_), .. })`, an `EVERY` that
  is an argument, and the dial in `generators.rs`. The to-do's range cannot start at 15: a stop is
  18 s long, so 30 is the least.
- **Doors that open on a beat.** `draw` is told the pulse, not where the song is, so it cannot
  move a stop onto a beat. `GeneratorKind::cycle` with stops on whole beats would do it, if the
  slide onto a song's place can be kept from throwing the doors open.
- **A starting moment for each lift.** Every surface that shows a look shares one source, and a
  source is not told which it is, so all lifts in a show open together.
- **A tint for the metal alone.** The colour tints the whole picture, as on every look.
- The UI test in `ui_tests/looks_tests.rs` (its point is the dial), the renders through
  `lumap render`, `docs/design/looks.md`, `docs/terms.json`, the changelog and the counts.

## Line for the looks page

**The lift**: a lift whose doors part on somewhere else every time, and now and then on somebody
already standing there; for a door or a tall panel, and on a wide wall a goods lift.

## Second reading

By somebody who did not write it. Read, never built: `rustfmt` and a Python copy of the timing
(the hash, the stops and the needle) and of the four pictures were all that ran.

**Checked as a compiler.** Every import from `generator/` (private `hash`, `value_noise`, public
`native_size`, `render_sized`, `canvas::{cover, off_line, smoothstep, Canvas}`) is visible from
`library/`; the scene files are called through `render_sized` only and were not edited. `Frame`
is `Send + Sync + 'static`, so `Behind` may move into `paint`. The scene is finished before the
lift's own `paint` starts, so no worker waits on another. In `Behind::at` the `_` arm is
guarded, so the two arms after it are reachable and the match is exhaustive. No other match on
`GeneratorKind` lacks a `_` arm.

**Fixed.**
- `the_lift.rs`, `Doorway::person` (new) and `Behind::lit`: on a real door (80 by 200 cm) the
  button stood at the very edge of the half that stays in sight, so the press was hidden. The
  stranger is now measured by the doorway's height or twice its width, the smaller. Nothing
  changes at 1:2 or wider.
- `the_lift.rs`, `Stranger::lit`: the hall behind them is dimmer (0.52 of full at most, was 0.72).
- `the_lift.rs`, `draw`: the metal is not worked out where the doors have left.
- `the_lift.rs`, the header: said two rises and "a second apart"; the light down the crack is a
  third, and near the edge of the doorway the last two are 0.6 s apart at speed 10.
- `the_lift_tests.rs`: the stranger's test runs on a narrow door too and holds the hall dim.
- `looks.rs`: the blurb says that somebody may be standing there "which may startle".

**The four checks.**
- FLASH: speed is held to 10 when set (`params.rs`) and again when drawn (`safe_speed`, `FASTEST`),
  the dial does not exist, and the look has no beat cycle. At 10 a stop gives a place at most three
  rises: the line of light (0.3 s long), the doors parting (from 0.38 s, over 0.24 s) and shutting
  (over by 1.42 s for the stranger, 1.82 s for a place). The next stop begins at least 1.2 s after
  the last has shut. Lamps: at most two rises in any second in the Python copy, each a few pixels.
  Behind the doors the clock is the look's own times 0.05, so speed 10 is half the scene's own
  speed 1: a crane's wing beats at most once a second (24 beats in 12 s, halved) in a spot a
  tenth of the picture wide, rain passes at most 0.63 times, the rest is slower. The slowing is a
  share of the clock, so it holds at every speed. By the letter, one spot under a wingtip could
  add two small rises to a door's one or two; that is a few pixels, far under the quarter of the
  picture a flash needs. The test's limit of 3 agrees with this, and its count includes the line
  of light.
- WHITE: every part is held at 0.92 before the tint, asserted at 236 of 255 with loud music. Of the four
  pictures the share near white is 1 % at most.
- EASING: line, doors, needle, button and head all move by `smoothstep`; the floor changes only
  while the doors are shut, and that is tested. There is no loop. The stranger is met by 3.8 s of
  warning (light, needle), then shown over 2.4 s by the doors, never cut in; stands still, never
  comes nearer, is near black on a dim hall. At speed 10 that is 0.24 s: a person who sets that
  has asked for it. Met by reading; whether it frightens anybody is for the rig.
- LOOPS: read against each loop in the table above; none found that it fails. The needle hardly
  moves between 1.25 and 2.3 s (0.120 to 0.127), but a lamp's level changes by about 4 %, so
  `animates` should hold on that.

**Cost, estimated, not measured.** Looks are drawn at about 256 by 256 pixels whatever the wall
(`GENERATOR_SIZE`), not at 960x540. Open, that is 65,000 pixels of its own and 117,000 of the
scene, on up to four threads. Hall, alley and airlock read their picture from a grid kept once at
exactly 256x456 (`EmbeddedTex::still`); the forest samples its picture afresh every frame, and
the moving light of all four is worked out every frame, so the scene costs what it costs as a
look of its own. About twice an ordinary look, which 8 ms should hold on four threads. Really
drawn at 960x540 it would probably not hold. Below 240 pixels on the long side the scene is drawn
at half size and the grid is not used. The scene's bytes are new every open frame, 467 KB.

**What a build is most likely to reject:** nothing certain. Then the brightness thresholds in the
tests, and `apart(..) > 5.0` (12.9 at the least in the Python copy).

**Left for the lane:** `cargo xtask check-docs` counts looks and patterns in the documents.

**Verdict: ready for the proving lane.** Not merged for good before D4 is answered or accepted.

## Proving

2026-12-22, by the proving lane, with six other looks on `crew5/integration-1`. It compiled and passed
clippy as it came; nothing in the look was changed.

```
$ cargo nextest run -p lumap-sources generator::library::the_lift
Summary [   1.269s] 10 tests run: 10 passed, 1129 skipped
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
- Cost: 1.01 ms a frame in `generator_costs`, in the test build and not a release build (the
  others: 0.00 to 7.59 ms).
- Drag: no dial, so no drag to test.
- No test in the app names this look: that a press on its tile puts it on a surface is not tested.
- Not done: nobody has looked at its picture, on a screen or on the rig.

## D4, answered 22 December

The owner made the scene pictures in `assets/scenes/` themselves, so they stay. Nothing about them
holds this look back any more.
