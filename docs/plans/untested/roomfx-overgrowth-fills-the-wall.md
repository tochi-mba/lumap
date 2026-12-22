# roomfx-overgrowth-fills-the-wall: the vines spread, wither, and only then make room for new ones

**Written, not proved.** `vines.rs` was built and filmed once (below); the tests as they now
stand have not been compiled or run.

## Files changed

- `crates/lumap-vision/src/room_fx/vines.rs`: a segment's place is reused only once it has
  withered; growth slows as the free places run out; tips turn away from overgrown parts and new
  vines start where the plant is thin; time is `f64`.
- `crates/lumap-vision/src/room_fx/vines_tests.rs`
- `CHANGELOG.md`, `docs/design/room-effects.md` (the generated pages under `site/docs` need
  `cargo xtask docs`).

## Tests written (name, and the exact command that runs them)

`cargo nextest run -p lumap-vision -E 'test(/room_fx::vines/)'`

- `the_wall_fills_and_then_breathes`: two minutes at intensity 0.75. Fails on the old code, which
  reused segments seconds old, had no old ages and covered a quarter of the wall.
- `at_full_strength_on_a_beat_nothing_is_taken_while_it_glows`: the same rule at full intensity
  with sound. Fails on the old code for the same reuse.
- `a_month_on_it_grows_as_it_did_at_first`: the clock set to 30 days. Fails with an `f32` clock,
  which cannot add a thirtieth of a second there.

Measurement, by hand (ages, coverage, ms a frame at 640x360, frames as PPM):
`LUMAP_VINES_DUMP=<folder> cargo test --release -p lumap-vision --lib measure_two -- --ignored --nocapture`

Seen so far: PPM frames an earlier run of that measurement left (written 14:59 to 15:00, after the
last edit of `vines.rs` at 14:55). Share of the 32-pixel squares outside the clutter with light in
them, counted from the frames by a script:

| | 10 s | 60 s | 120 s | 180 to 600 s |
|---|---|---|---|---|
| before | 23 % | 24 % | 25 % | not filmed |
| after | 35 % | 60 % | 64 % | 64 to 79 % |

By eye: before, one tangled patch by the shadow. After, vines over the door frame, shelf and most
of the wall, but as an open net with large dark gaps at 60 and 120 s. It spreads; it does not
cover the wall solidly.

## To check by hand in the app

- Design > Library > Room FX > Bioluminescent overgrowth, two minutes at the usual intensity:
  does it look full enough? If not, raise `SEGMENTS` or `CELL_MIN`, minding the frame time.
- Frame time at 640x360 with the plant full: no figure survives; the target is 8 ms.

## To check on the real rig

- Leave it on for a few hours: it goes on growing and withering.

## Least sure of

- The number bars in the tests: over 10 segments in each ten-second age band and over half the
  squares covered at 120 s (64 % in the frames, counted by light and not by segment ends), and,
  at full strength, over 1000 places reused and over half of `SEGMENTS` alive.
- `covered` in the tests and the full-strength test: never compiled.
- Up to 2200 segments are looked over every frame (`survey`): should be cheap, not timed.

## Left on the to-do

- Withering over about 2 s when the look is taken off (outside `vines.rs`).
- A new Library tile picture, if the present one shows the old look.

## Second reading 2026-12-22

Read, not built or run. `vines.rs` here is the file as last edited at 14:55, before the frames above
were filmed; only the tests were edited after that.

Checked by reading: every name, type, cast and borrow in both files; the callers
(`crates/lumap-session/src/room/nature.rs`); the cost and the light.

- Cost: `survey` goes over the segments once a frame, as `brush` and `render` already did. Adding
  a segment takes a place from the `free` list and looks nothing over; a sprout looks at no more
  than six segments, four sprouts a frame at most. Nothing is quadratic. Milliseconds: not timed.
- Flash: no new pulse. A segment comes up over 0.4 s and withers over at least 10 s, lives differ
  from vine to vine, and the ripple is under half a cycle a second. The bloom on the beat (32
  places of up to 2200) is as it was. No flash counter was run over it.

The numbers in the tests were tried on a throwaway JavaScript port of the simulation (not in the
repository; no rendering, `f64` sums, so not the same plant as the Rust one). Over 40 other seeds,
two minutes at 0.75:

| | bar | lowest | middle |
|---|---|---|---|
| segments alive at 10 s | 1100 | 1271 | 1656 |
| oldest segment, worst frame from 60 s | was 40 s, now 30 s | 36 s | 45 s |
| fewest in a ten-second age band | was 20, now 10 | 29 | 148 |
| share of squares covered at 120 s | 0.5 | 0.58 | 0.69 |

At full strength on the beat (5 seeds) about 4000 places were reused, against the bar of 1000.

Fixed, tests only:

- `the_wall_fills_and_then_breathes` took a segment's age from before the step, but the step moves
  the clock on first and may reuse a place in the frame its segment is gone. It would have failed:
  in the port about half of the reuses were such ones.
- The two bars above that left little or no margin.
- `a_month_on_it_grows_as_it_did_at_first` rested on place 0 being taken again within 80 s; the
  free list gives place 0 last. It now counts what has grown since.

Left open: the frame time with the plant full; whether it looks full enough on film (an open net,
about two thirds of the squares); the 2 s wither when the look is taken off, which the to-do asks
for, so the to-do is not finished by this change.

For the lane, first:

1. `cargo clippy -p lumap-vision --all-targets -- -D warnings`
2. `cargo nextest run -p lumap-vision -E 'test(/room_fx::vines/)'`
3. `LUMAP_VINES_DUMP=<folder> cargo test --release -p lumap-vision --lib measure_two -- --ignored --nocapture`
4. `cargo xtask docs`, and commit the pages it writes.

Most likely to fail to compile: `covered` in `vines_tests.rs` (`u32` index sums and the closures over
`&u32`); `ages` there (a private method called through a filter's `&&Seg`); `segments()` in `vines.rs`
(a closure over `self` in a returned iterator, which needs edition 2021 captures).

## Proved 2026-12-22

Run on 2026-12-22 on the merged batch (copilot, overgrowth, draw-thread, docs, clocks):

- `cargo check --workspace --all-features --tests`: `Finished` in 8m 55s, no warning.
- `cargo clippy --workspace --all-features --all-targets -- -D warnings`: `Finished` in 2m 35s, exit 0.
- `cargo nextest run -p lumap-vision -p lumap-session -p lumap-core -p xtask --all-features --no-fail-fast`:
  `3507 tests run: 3490 passed (3 slow), 17 failed, 10 skipped`. 15 of the 17 are in CI's list of failures on the
  base; the other two were this batch's and are fixed (`prints`, `names_tests`).
- After those fixes: `cargo nextest run -p xtask --all-features`: `105 tests run: 105 passed`;
  `cargo xtask check-docs`: `docs agree with the code`; `cargo xtask check-site-docs`: `current (109 files)`.
- The build folder began as hard links to another worktree's, so the logs were checked: every lumap crate was
  compiled from this worktree, and the libraries the tests linked are not shared.

Merged by hand in one place: `prove` blooms on `drive.hit()` (the raw beat and *Big moment now*), the branch on the
sized beat; the merge keeps `drive.hit()` and takes the branch's pace. Nothing else was changed.

Review: does what the to-do asks but for the 2 s wither, which stays on it. All three new tests pass, and by reading
each fails on the old code: two on the reuse of glowing segments, one on the `f32` clock. The old code was not run
against them.

Not proved here: the frame time with the plant full (the measurement was not run), how it looks on film, the rig. An
open net over about two thirds of the wall is accepted for now by the lead; look at it on the real wall.

### On CI, 2026-12-22

Run 51139162472 on `96ba870a` (branch `todos/lead-batch1`): *Format, clippy, docs*, *Website* and *Licences* pass.
Linux tests, all features: `6262 tests run: 6225 passed, 37 failed, 18 skipped`. The 37 names are the 37 that fail on
the base; none is new. Windows and macOS were not run.
