# Koi under the table

Written, not built or run. The drawing was tried first as a throwaway Python copy of the same
sums, and the pictures and counts from that copy are named below as such: they say the idea holds,
not that the Rust does.

**Why it is safe for people in the room**

1. *No more than three rises of light a second, at any speed.* By how it is drawn: nothing holds it
   and the shared flash table does not name it. The fish are dim, their two colours are under a tenth
   of full light apart, and the swim, the tail and the rises are slow. The numbers are in "Second
   reading". Music and songs do not move it at all.
2. *Nothing is white.* Every layer is mixed in (`mix`), never added. Tinted white, the brightest
   colour part of any pixel is about 163 of 255; a test holds it to 168. In the copies 82 % or more
   of the picture was true black.
3. *Eased.* A rise is a sine squared, 0 at both ends; the ring and the glints fade in and out. A
   cue's own fade brings the look in with the fish already swimming.
4. *The tests that loop over every look:*
   - `flash_tests.rs`: point 1. It is not a floor that flashes by itself, so the named lists there do not change.
   - `wall_tests.rs` `no_look_jumps_where_its_loop_comes_round` (12 s and 20 s, both 4 s into
     a rise; the look's own test looks at where rises begin): each fish's place is counted in rounds of its closed loop, and a rise starts from
     nothing. The square-size check: it has no arm in `native_size`.
   - `generator/mod.rs`: deterministic, animates, tint and alpha honoured (the tint scales the whole
     picture), silence draws the same, any shape, and cost (`no_generator_costs_many_times_what_the_others_do`).
   - lumap-core `looks_tests.rs`: the unique name, a look for the kind, the label is the look's name,
     no cycle and no beats, the count (59 to 60). The list of looks that move with the music is unchanged.
   - `project/dial_tests.rs`: it has no dial and does not know the hour, so the lists there stand.
   - `project/tests.rs`: the count of kinds (63 to 64), unique labels.
   - `project/flashing.rs`: not in the table, so it runs at up to 10, the most any look may.
   - `parity_all_content.rs`: every look is drawn end to end; more than 20 pixels lit.
   - the app's `ui_tests/looks_tests.rs`: one new test, below.

## Files changed

- `crates/lumap-sources/src/generator/library/koi_under_the_table.rs` (new: the drawing and its tests)
- `crates/lumap-sources/src/generator/library/mod.rs` (its `mod` line and arm)
- `crates/lumap-core/src/project/source_types.rs` (the variant `KoiUnderTheTable`, `koi_under_the_table`
  in a file; no `SCHEMA_VERSION` bump: no old file holds it and nothing else changed)
- `crates/lumap-core/src/project/generators.rs` (`ALL`, `category` Nature, `label`)
- `crates/lumap-core/src/looks.rs` (the look, last of the Nature group)
- `crates/lumap-core/src/looks_tests.rs`, `crates/lumap-core/src/project/tests.rs` (counts)
- `crates/lumap-app/src/editor/ui_tests/looks_tests.rs` (one test)
- `todo/look-koi-under-the-table.md` (rewritten to what is left)

## Tests written

`cargo nextest run -p lumap-sources generator::library::koi_under_the_table`:

- `no_part_of_a_fish_crosses_the_edge_in_ten_minutes`
- `what_is_drawn_of_a_fish_stays_within_its_reach`
- `fish_of_both_colours_on_black_at_any_shape_and_nothing_near_white`
- `the_same_moment_is_the_same_picture`
- `a_rise_comes_and_goes_softly_and_turns_the_fish_gold`
- `neither_the_music_nor_a_song_moves_it`
- `a_patch_on_a_fish_is_less_than_a_flash`
- `a_ring_on_black_water_is_less_than_a_flash`
- `no_single_pixel_brightens_more_than_three_times_a_second_at_the_fastest`

`cargo nextest run -p lumap-app koi_under_the_table`:

- `koi_under_the_table_goes_on_the_chosen_surface_and_one_undo_takes_it_away`

Changed: `cargo nextest run -p lumap-core looks project`, then
`cargo nextest run -p lumap-sources generator` and `cargo nextest run -p lumap-render --test parity_all_content`.

## To check by hand in the app

- Library, Looks, Nature: the tile shows small fish on black and no music badge.
- Put it on a wide, a tall and a square surface: the fish turn near the edge of each, none is cut off.
- Watch five minutes: no fish jumps, creases at a turn, or swims backwards.
- Speed at 4: no warning, and the fish still swim calmly.
- Play a song, with "Move with the music" switched on by hand: nothing changes, nothing darts.
- 600 frames at 960x540 in a release build: median, worst and first.

## To check on the real rig

- On a matte table top from above: they read as fish from a chair, and the pond's edge is the table's.
- Whether the fish are bright enough on a real table: they are dim on purpose (see "Second reading").
- On a varnished top: how much light reaches the wall, and whether a cloth cures it.
- Whether the faint glints show at all with a lamp on.

## Least sure of

- Nothing was compiled. Lines a compiler or clippy may question: the closures that write `dots[i]`
  while `self` is borrowed in `lay` and `lay_fins`; `rises.iter().filter(|r| (*i..i + RATE).contains(r))`,
  copied from `flash_tests.rs`; `[u8; 3].map(u16::from)` in the test's `count`.
- The cost is a guess: twenty discs a fish with a patch sum a pixel, on one thread.
- The size and pace (a fish is a quarter of the table's short side and swims a twenty-fifth of it a
  second at speed 1) were judged from still pictures of the Python copy, never moving.

## Left on the to-do

The dial (it goes through `render_dialled` in `library/mod.rs`), the pins (no source is
told its surface's pins), the hour, and any answer to music. The
blurb promises none of them. Docs, counts in words and the changelog are the lane's.

## Line for the looks page

**Koi under the table**: slow orange and white fish swim in a dark pond and turn at the table's edges; now and then one rises with a ring and rolls over gold.

## Second reading

By an agent that did not write it. Nothing was built or run; the counts below are from a throwaway C
copy of the same sums, which first gave the writer's own result again (three a second at speed 2,
four on two pixels at speed 3).

**What was wrong.** As written, the look was safe only because it was held at speed 2. Run at 10 it
gave up to eight rises a second at one pixel. The hold does not cover a song that starts, which slid the
look by up to two seconds of swimming inside one beat, nor a tempo over 240 a minute. The gold followed
`bass`, which can step within a frame. And the shared flash table is for looks that flash a quarter of
the picture: this never does, so its warning would have said something untrue.

**What was changed** (all in `koi_under_the_table.rs` unless named; the constants are at its top):

- The arm in `flashing.rs` is gone: that file is as it was before this look.
- `cycle` is gone (`generators.rs`), so a song has no hold on the look's clock.
- The music answer is gone: `audio_reactive: false` (`looks.rs`), the music list in `looks_tests.rs` is
  as it was, and the app's test expects `false`. `draw` keeps an unused `_pulse` only so that `render`
  in `library/mod.rs` still uses its argument if this look is merged alone.
- Dimmer fish: `ORANGE`, `PALE`, `GOLD`. Orange gives 0.11 of full light and the white 0.16, so a patch
  going by is no rise. Before, they were 0.25 and 0.68.
- Slower: `PACE` 0.05 to 0.04, the tail 0.4 to 0.2 beats a second (`WAG`), a rise every 8 s and not 4
  (`EVERY`, `RISE`, `BREAKS`, and the ring's own `RING_LASTS`).
- `SHADE` 0.45 to 0.6 (darker sides), and `girth` is never under 0.3: at 0.22 the root of the tail was
  drawn as a row of dots.
- Tests: the count runs at the real top speed (10) over four sizes and starts, and also refuses three a
  second on more than one pixel in 200; the brightness limit is 168 and not 236; new tests for the
  patches and for a song that starts. Removed with what they tested: `a_beat_alone_changes_nothing`
  (now inside `neither_the_music_nor_a_song_moves_it`) and `a_song_brings_one_rise_a_cycle`.

**The four checks**

1. FLASH: speed 10 is the most any path gives (`/source/<id>/speed` is clamped to 0 to 10, the slider
   stops at 4, `safe_speed` clamps a file). At 10, counting every single pixel and any rise of a tenth of
   full light: never four in a second. Pixels that reach three: 1 of 2304 in ten minutes at 48x48, 1 of
   4096 in a minute at 64x64, 10 of 65536 in half a minute at 256x256, none at 64x36, 36x64, 96x24,
   24x96, or running backwards. Fish cover under a fifth of the picture, so the shared measure (a quarter
   of the picture) reads next to nothing.
2. WHITE: the brightest colour part is about 163 of 255 with a white tint; asserted at 168 or less.
3. EASING: a rise, its gold, the ring and the glints all begin and end at nothing. The loops are closed
   curves counted in rounds, so there is no seam; tested at five rise seams and both ends of a ring.
   The box a loop lies in is the picture less 0.085, and a fish reaches 0.080 at most from its loop.
4. LOOPS: every test over all looks or kinds was read against it (`generator/mod.rs`, `looks.rs`,
   `helpers_tests.rs`, `wall_tests.rs`, `flash_tests.rs`, lumap-core, `parity_all_content.rs`).

**Most likely to be refused by a build:** nothing certain. Watch `no_generator_costs_many_times_what_the_others_do`
(its cost was never measured), and the counts of looks and kinds when other looks are merged.

**Left to a person:** the fish are much dimmer than first drawn. That is what makes them safe; if they are
too dim on a table, a brighter fish needs the count run again, not a hold.

Verdict: ready for the proving lane, once a third agent has read the new constants and tests.

## Third reading

By an agent that wrote neither the look nor its second reading. Nothing was built or run; the counts are
from a new C copy, written from the Rust and kept out of the repository.

**As a compiler.** Every name, signature, borrow and cast was read against `canvas.rs`, `scratch.rs`,
`pulse.rs`, `song_lock.rs` and `generator/mod.rs`; nothing found that a build should refuse. Nothing
in the workspace still names the kind in `flashing.rs`, in `cycle`, or in the list of looks that move
with the music.

**The count, again.** A rise is a tenth of full light at one pixel. At speed 10 or -10, thirty pictures a
second unless said, no pixel had a fourth rise in any second:

| Size | Show time | Pixels that ever reach three |
|---|---|---|
| 48x48, three starts, one backwards | 4 h each | 47, 49 and 54 of 2304 |
| 36x64 | 4 h | 17 of 2304 |
| 32x32, forwards and backwards | 50 min each | 2 and 5 of 1024 |
| 64x64 | 20 min | 18 of 4096 |
| 64x64, backwards, 60 pictures a second | 10 min | 19 of 4096 |
| 128x72, forwards and backwards | 10 min each | 5 and 0 of 9216 |
| 72x128 | 10 min | 3 of 9216 |
| 160x40 | 10 min | 1 of 6400 |
| 341x192, forwards and backwards | 2 min each | 1 and 7 of 65472 |
| 256x256 | 2 min | 67 of 65536 |

- Margin: still never four when a rise is counted from 0.08 (20 min), nor at speed 12 (20 min), which
  nothing can set. It is a count and not a proof: seven fish could in principle meet at one place.
- Three is reached in every shape given long enough, so the second reading's "none at 64x36" is
  its short run, not a property of the shape. What does not change with size is that it is a scattered
  pixel and that four never came.
- "Start again" cuts to the first picture, a rise by itself. Pressed about once a second for 20 minutes:
  never four. Pressed two to five times a second for as long: four on 41 pixels of 2304. That is the
  hand's own rate, not the look's.
- Brightest colour part: 164 of 255 in every run (the test holds it to 168).

**The two removed tests.** `a_beat_alone_changes_nothing` was only partly covered: its replacement
drew one pulse, at the top of a beat. The pulse between two beats is back, in
`neither_the_music_nor_a_song_moves_it`. `a_song_brings_one_rise_a_cycle` also held rings to under one a
second at the fastest; at speed 10 they now come every 0.8 s. A new test,
`a_ring_on_black_water_is_less_than_a_flash`, holds why that is safe: a ring gives about 0.055 of full
light at most.

**Also changed:** the line above on `wall_tests.rs` still called 12 s and 20 s the start of a rise. The
to-do tells the truth: the music answer is there as work not done.

**Least sure of:** the cost in an unoptimised build, against the ten-times-the-middle test; and whether
fish this dim read as fish on a real table.

Verdict: ready for the proving lane.
