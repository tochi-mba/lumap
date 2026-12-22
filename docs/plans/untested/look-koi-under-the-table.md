# Koi under the table

Written, not built or run. The drawing was tried first as a throwaway Python copy of the same
sums, and the pictures and counts from that copy are named below as such: they say the idea holds,
not that the Rust does.

**Why it is safe for people in the room**

1. *No more than three rises of light a second.* `GeneratorKind::flashes_per_second` gives this
   look 1.5 a second at speed 1, so the existing `safe_speed` draws it at speed 2 at most; the look
   has no limiter of its own. The Python copy, counting every single pixel (stricter than the
   quarter of the picture in `flash_tests.rs`) over 60 s at speed 2 at seven sizes and starting
   times, found three a second at most, and four on two pixels at speed 3. That is why the hold is
   at 2. The music only turns the risen fish more golden, by `bass` (the last bar's loudness); the
   beat itself (`beat_hit`, `beat_phase`, `env`) is not read at all.
2. *Nothing is white.* Every layer is mixed in (`mix`), never added, so no pixel passes 0.92 of
   full light, the most any colour constant has. In the copy 87 % or more of the picture was true black.
3. *Eased.* A rise is a sine squared, 0 at both ends; the ring and the glints fade in and out. A
   cue's own fade brings the look in with the fish already swimming.
4. *The tests that loop over every look:*
   - `flash_tests.rs`: point 1. It is not a floor that flashes by itself, so the named lists there do not change.
   - `wall_tests.rs` `no_look_jumps_where_its_loop_comes_round` (12 s and 20 s, both the start of a
     rise): each fish's place is counted in rounds of its closed loop, and a rise starts from
     nothing. The square-size check: it has no arm in `native_size`.
   - `generator/mod.rs`: deterministic, animates, tint and alpha honoured (the tint scales the whole
     picture), silence draws the same, any shape, and cost (`no_generator_costs_many_times_what_the_others_do`).
   - lumap-core `looks_tests.rs`: the unique name, a look for the kind, the label is the look's name,
     beats a cycle, the list of looks that move with the music (this one added), the count (59 to 60).
   - `project/dial_tests.rs`: it has no dial and does not know the hour, so the lists there stand.
   - `project/tests.rs`: the count of kinds (63 to 64), unique labels.
   - `project/flashing.rs`: held at 2, above the 1.2 asked for; eight beats a cycle against a least of six.
   - `parity_all_content.rs`: every look is drawn end to end; more than 20 pixels lit.
   - the app's `ui_tests/looks_tests.rs`: one new test, below.

## Files changed

- `crates/lumap-sources/src/generator/library/koi_under_the_table.rs` (new: the drawing and its tests)
- `crates/lumap-sources/src/generator/library/mod.rs` (its `mod` line and arm)
- `crates/lumap-core/src/project/source_types.rs` (the variant `KoiUnderTheTable`, `koi_under_the_table`
  in a file; no `SCHEMA_VERSION` bump: no old file holds it and nothing else changed)
- `crates/lumap-core/src/project/generators.rs` (`cycle`, `ALL`, `category` Nature, `label`)
- `crates/lumap-core/src/project/flashing.rs` (its rate)
- `crates/lumap-core/src/looks.rs` (the look, last of the Nature group)
- `crates/lumap-core/src/looks_tests.rs`, `crates/lumap-core/src/project/tests.rs` (counts and the music list)
- `crates/lumap-app/src/editor/ui_tests/looks_tests.rs` (one test)
- `todo/look-koi-under-the-table.md` (rewritten to what is left)

## Tests written

`cargo nextest run -p lumap-sources generator::library::koi_under_the_table`:

- `no_part_of_a_fish_crosses_the_edge_in_ten_minutes`
- `what_is_drawn_of_a_fish_stays_within_its_reach`
- `fish_of_both_colours_on_black_at_any_shape_and_nothing_near_white`
- `the_same_moment_is_the_same_picture`
- `a_rise_comes_and_goes_softly_and_music_turns_it_gold`
- `a_beat_alone_changes_nothing`
- `a_song_brings_one_rise_a_cycle`
- `no_single_pixel_brightens_more_than_three_times_a_second_at_the_fastest`

`cargo nextest run -p lumap-app koi_under_the_table`:

- `koi_under_the_table_goes_on_the_chosen_surface_and_one_undo_takes_it_away`

Changed: `cargo nextest run -p lumap-core looks project`, then
`cargo nextest run -p lumap-sources generator` and `cargo nextest run -p lumap-render --test parity_all_content`.

## To check by hand in the app

- Library, Looks, Nature: the tile shows small fish on black and the music badge.
- Put it on a wide, a tall and a square surface: the fish turn near the edge of each, none is cut off.
- Watch five minutes: no fish jumps, creases at a turn, or swims backwards.
- Speed at 4: the warning says it is drawn no faster than at speed 2.0.
- Play a song lumap listened to, with "Keep the song's beat" on: a fish rises every eight beats, and
  how the fish slide on to the beat when the song starts looks like a dart, not a jump.
- 600 frames at 960x540 in a release build: median, worst and first.

## To check on the real rig

- On a matte table top from above: they read as fish from a chair, and the pond's edge is the table's.
- On a varnished top: how much light reaches the wall, and whether a cloth cures it.
- Whether the faint glints show at all with a lamp on.

## Least sure of

- Nothing was compiled. Lines a compiler or clippy may question: the closures that write `dots[i]`
  while `self` is borrowed in `lay` and `lay_fins`; `rises.iter().filter(|r| (*i..i + RATE).contains(r))`,
  copied from `flash_tests.rs`; `[u8; 3].map(u16::from)` in the test's `count`.
- `flashing.rs` speaks of a quarter of the picture flashing; this look never does that, and is given
  a rate to hold single places. So the speed warning's words ("would flash 6.0 times a second")
  overstate it. A side effect: at speeds over 0.67 it hears the music softly, which `draw` allows for.
- A song that starts while it is on the wall slides it by up to two seconds of swimming within one
  beat. For that beat it moves faster than speed 2; this was not counted.
- With "Keep the song's beat" the tempo sets the pace: eight beats at 180 a minute is speed 1.5.
  Above 240 a minute it passes speed 2.
- The cost is a guess: twenty discs a fish with a patch sum a pixel, on one thread.
- The size and pace (a fish is a quarter of the table's short side and swims a twentieth of it a
  second) were judged from still pictures of the Python copy, never moving.

## Left on the to-do

The dial (a look in `library/` is not told it: `helpers.rs` must hand it over), the pins (no source is
told its surface's pins), the hour, and a rise on the beat of music lumap has not listened to. The
blurb promises none of them. Docs, counts in words and the changelog are the lane's.

## Line for the looks page

**Koi under the table**: slow orange and white fish swim in a dark pond and turn at the table's edges; now and then one rises with a ring and rolls over gold.
