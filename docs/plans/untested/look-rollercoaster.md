# Rollercoaster

Written, not built or run. No Rust here has been compiled. The same sums were first tried in a
throwaway numpy copy (not in the repository): five shapes were looked at as pictures, and the
counts quoted below come from it. That says something about the design and nothing about this code.

## Files changed

- `crates/lumap-sources/src/generator/library/rollercoaster.rs` (new): the drawing.
- `crates/lumap-sources/src/generator/library/rollercoaster_tests.rs` (new): its tests.
- `crates/lumap-sources/src/generator/library/mod.rs`: the `mod` line, the arm in `render` and the
  arm in `render_dialled` (it replaces the placeholder body, as other looks with a dial do).
- `crates/lumap-core/src/project/source_types.rs`: `GeneratorKind::Rollercoaster`, last.
- `crates/lumap-core/src/project/generators.rs`: `ALL` (64), category Edges, label, dial, `cycle`,
  `has_beginning`.
- `crates/lumap-core/src/looks.rs`: the look, last of the Edges group.
- Pinned counts and lists: `looks_tests.rs` (60 looks), `project/tests.rs` (64 kinds),
  `project/dial_tests.rs` (it has a dial and a beginning).
- `crates/lumap-app/src/editor/ui_tests/looks_tests.rs`: one new test.

No `SCHEMA_VERSION` bump: a kind is saved by its name (`rollercoaster`, serde snake case) and no old
file holds that name. No other `match` over `GeneratorKind` lacks a `_` arm.

## Tests written

`cargo nextest run -p lumap-sources generator::library::rollercoaster`:

- `the_train_hangs_at_the_top_corner_and_is_fastest_at_the_bottom_right`
- `the_train_never_goes_backwards_and_its_lap_closes`
- `a_place_on_the_track_is_found_again_from_its_point`
- `a_render_shows_it_hanging_at_the_top_corner_with_its_arms_up`
- `the_hat_comes_off_floats_down_and_is_caught`
- `a_round_of_three_laps_comes_back_to_the_picture_it_started_with`
- `it_draws_at_every_shape_mostly_black_and_never_white`
- `the_same_moment_and_music_draw_the_same_picture`
- `the_dial_couples_one_to_eight_cars_and_moves_none`
- `no_colour_follows_another_with_a_tenth_of_full_light_more`
- `a_whole_train_going_by_lights_a_place_up_once`
- `as_fast_as_it_goes_with_music_and_its_dial_dragged_it_never_flashes`
- `the_bulbs_glow_with_the_bass_and_a_beat_alone_does_nothing`
- `held_on_a_song_a_lap_is_whole_bars_and_the_drop_lands_on_a_first_beat`
- `it_has_a_beginning_and_comes_still_without_music`

`cargo nextest run -p lumap-app the_rollercoaster_goes_on_a_surface`:

- `the_rollercoaster_goes_on_a_surface_starts_again_and_one_undo_takes_it_away`

Shared: `cargo nextest run -p lumap-core looks project::`, `cargo nextest run -p lumap-sources generator::`
and `cargo nextest run -p lumap-render --test parity_all_content`.

### Safety, by the four checks

1. **At most three brightenings a second anywhere.** Eight bright cars with black gaps would light
   the same place eight times in a moment at the bottom. So the gaps are lit as well: every car is at
   least as bright as the gap in red, green and blue, and brighter by less than a tenth of full light
   in all, so whatever the tint, one car after another is not a rise. Riders, arms and hat together
   are under a tenth over black. A place therefore rises once as the train comes: once in a 12 s lap,
   0.83 times a second at speed 10. No held speed and no limiter is needed, and `SongLock` sliding
   half a lap in one beat is still one pass. Music only adds 12 % to the bulbs, by the slow `bass`,
   under a tenth even switched on at once. The numpy copy counted at most one rise a pixel a lap
   (1, 5 and 8 cars; square, door, shelf), and no fourth rise in a second in a drag of the dial at
   speed 10.
2. **Nothing white.** No pixel has all three parts over 100 of 255 and no part over 235; more than
   70 % is true black (the copy had 88 to 94 %).
3. **Eased, no jump.** Nothing appears or leaves by itself; the train runs through the end of the
   lap, and the hat leaves and lands where the head is. Two cuts a person asks for: *Start again*, and
   a step of the dial, which puts one car on the end or takes it off and moves no other.
4. **Tests over every look or kind**, read one by one:
   - `looks_tests.rs`: unique name, has a look, label equals name, off without music, plain id.
   - `dial_tests.rs`: last in the pinned list, as in `ALL`; default 4/7 is five cars; ASCII.
   - `project/tests.rs`: the count and unique labels.
   - `flashing.rs`: no rate, so left at any speed; its cycle has no fewest beats.
   - `flash_tests.rs`: the train covers far under a quarter, and lights a place once a lap.
   - `wall_tests.rs`: 12 s is its lap's end and 20 s is the drop: smooth at both (copy at 12 s: 0.44,
     0.33 and 0.29 steps); 256 square.
   - `generator/mod.rs`: deterministic, moves between 1.25 and 2.3 s, tint and alpha through
     `Canvas::paint`, takes the shape asked for, quiet equals no music.
   - `helpers_tests.rs`: told nothing it is `render_live`; the default dial draws the same.
   - `generator/looks.rs`: drawn by `library::render`, which is counted there.
   - `parity_all_content.rs`: the bulbs and the train light well over 20 of 64x36 pixels.
   - The app's `looks_tests.rs` has no loop over looks; the new test covers this one.

## To check by hand in the app

- The Library tile *Rollercoaster* at its small size: a ring of bulbs with a coloured streak.
- On a door, a square, a window and a long shelf: slow climb, hang, fall, race, brake.
- *Cars (1 to 8)*, *Start again*, and *Keep the song's beat* with a song: the drop on a bar's one.
- `lumap render` at the three shapes, and 600 frames at 960x540 in a release build.

## To check on the real rig

- Whether the cars are bright enough and tell apart. They are coloured rather than bright (about an
  eighth of full light each) because of check 1; the riders and the hat are dimmer still.
- Whether a car, 5.5 % of the short side high and 8.5 % long, survives a soft picture.

## Least sure of

- The track runs 14 % of the short side in from the edge, with the cars outside it. The to-do says
  the edge itself is the track; outside is what lets the riders sit upright with their arms up at
  the top. They hang head down along the bottom.
- "Fastest at the bottom right" is tested for the middle of the train. The front is by then about a
  quarter of the short side further on, near the middle of the bottom of a door or a square.
- Cars bend with the track rather than turning as stiff boxes: that is what keeps check 1 exact.
- The hat comes off every third lap ("now and then"), and on a wide shelf it crosses in 5 s.
- The tint colours everything, not the track alone: `every_generator_is_deterministic_and_consistent`
  asks that of every kind. The look comes in white, and the bulbs are warm by themselves.
- A small list of tracks (four sizes) is kept in a `static` behind a lock; the first frame of a size
  works it out while holding the lock. Neither that nor a frame has been timed.
- Two of the counting tests draw 660 and 240 small pictures; how long that takes unoptimised is not known.
- Compiler doubts: `.0 .1` on the nested tuple in `timetable`; closures as `fn(&[u8]) -> bool` in the
  shapes test; `g.size` set from a grandchild module.

## Left on the to-do

- *Move with the music* does not fit the lap to the song: in the code that is the box beside it,
  *Keep the song's beat*, which this look now has (`cycle`: 24 beats). Whether one should switch the
  other on is a question for every look, not this one.
- The hint "Fewer cars show better on a small frame": a `Dial` has no hint to put it in.
- The renders, the timings, the guide, the changelog, the try-out card and the counts of looks.

## Lines the lane must add

1. `docs/terms.json`, with the other looks:

   ```
     {"name": "Rollercoaster", "also": [], "how": "N", "goes_to": "design/looks.md#edges-walls-nature-and-the-rest", "group": "Looks", "says": "A look. A little train climbs one side of the frame and drops down the other. For a door frame, a picture frame or a window."},
   ```

2. `docs/ordinary-names.txt`, after `Card`:

   ```
   Cars (1 to 8)
   ```

3. `docs/design/looks.md`, in the table of edge looks:

   ```
   | Rollercoaster | A little train that climbs one side and drops down the other | A door frame, a picture frame, a window |
   ```

## Line for the looks page

**Rollercoaster**: A little train climbs one side of the frame, hangs at the top corner with its arms up, and drops down the other side.
