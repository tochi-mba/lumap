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

**Needed in a file held by another crew, or every look in `library/` fails.** In
`crates/lumap-sources/src/generator/looks.rs`, test
`the_look_generators_render_and_the_first_batch_kinds_do_not`, the list `elsewhere` does not know
the `library` folder. After its `seasonal` line it needs:

    .or_else(|| super::super::library::render(kind, 1.0, c, [1.0; 4], quiet))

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
| `generator/looks.rs`: `the_look_generators_render...` | **fails until the line above is added** |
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
- The scenes' photographs are the ones whose licence is still open (decision D4). The lift draws
  whatever `render_sized` draws for them, so it follows whatever is decided.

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
