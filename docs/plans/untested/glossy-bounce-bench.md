# glossy-bounce-bench

Written, not built or run. A bench room, a test of a known fault and a decision; what a scan reads is unchanged.

## Files changed

- `crates/lumap-vision/src/scan_bench/room.rs`: `Face::gloss`, `Room::mirrored`, `Room::cupboard` (and
  `Room::white`, what `plain` and `cupboard` share).
- `crates/lumap-vision/src/scan_bench/photo.rs`: a glossy face also shows, softened, what it mirrors. A face without gloss
  is drawn as before.
- `crates/lumap-vision/src/scan_bench/tests.rs`: one test. `scan_bench/mod.rs`: its list of what is not drawn.
- `graycode_direct.rs`, `graycode_softread.rs`, `trouble.rs` (same folder): `CLIPPED` is now `exposure::CLIPPED`, which
  was there already. `softread` and `trouble` pass it on, because `graycode.rs`, `closeup` and `doubt.rs` use it there.
- `docs/plans/one-scan.md`: the decision and its numbers, "A sharp reflection".
- `todo/wide-stripes-swing-alike.md`: new, the check that was decided on. `todo/glossy-bounce-bench.md`: a note.

## Tests written

- `a_glossy_side_is_read_where_its_reflection_lies_and_a_matt_one_is_not`:
  `cargo nextest run -p lumap-vision a_glossy_side_is_read`. It asserts today's fault (at least a quarter of the readings on
  the glossy side are over 8 projector px off) beside the matt side, which reads right. To see it go red, put `gloss: 0.0` back in
  `cupboard`. The Python copy gave 772 read, 2 wrong when matt; 394 read, 220 wrong when glossy. It prints lumap's own.
- Must stay green: `cargo nextest run -p lumap-vision scan_bench`, above all `every_system_draws_the_same_photo`, which
  pins that a room without gloss is drawn to the same bit.

## To check by hand in the app

Nothing: no behaviour changed.

## To check on the real rig

Nothing for this change. `wide-stripes-swing-alike` will need a glossy cupboard or a picture's glass.

## Least sure of

- Every number in `one-scan.md` is from a throwaway Python copy of the drawing and the decoder. It leaves out the exposure
  fit, the noise estimate (taken as its floor) and the sub-pixel step, and the drawing looks at 4 places in every pixel where
  lumap looks at 36 on edges. The test's limits are far from the numbers for that reason. If it fails, compare what
  it prints with them before touching a limit, and correct the table.
- How long two scans of the small room take in the unoptimised test run: 25 mirrored rays from each place of the side.
- `scan-bench` has unpushed work on the owner's PC (its notes) in these same files; the two may need merging by hand.

## Left on the to-do

- Nothing but the proof. The to-do's other wish, a check that catches it, is `wide-stripes-swing-alike`: it changes what a scan
  marks as unsure, which the to-do says is a second task.
- `outline::BLOWN`, `framing::BURNT` and `side_snap`'s `BURNT` are 250 too. They were not in the to-do and stay.

## Changelog line

None needed: nothing a person would notice. If the lane wants one: The scan bench has a room with a glossy cupboard, which
shows that a scan reads a mirroring side in the wrong place.

## Second reading

By an agent that did not write it. Nothing was compiled.

- **A face without gloss is drawn to the same bit.** The closure `put` holds the old lines in the old order: the same
  `f64` sums, the same casts, the same `sigmas` push, the same `1 / (n * n)` as `f32`. A matt face stops at `gloss <= 0`
  before any ray, so the samples are the same list in the same order, and so are the blurs, the exposure and the light. No
  random number is drawn for gloss; `plain` builds the same room through `white`. `every_system_draws_the_same_photo` proves it.
- **`CLIPPED`.** All three were `u8` 250, as `exposure::CLIPPED` is, and no use changed: clipped is always `>=`, readable
  always `<`. `trouble::CLIPPED` and `softread::CLIPPED` still reach their users.
- **The mirror.** The ray is turned about the face's normal and tilted only along the face, so it always leaves the front and
  cannot meet its own face. The camera (x 0.3) and the projector (x -0.1) both see the cupboard's right side (x -0.6), and
  the ray goes on to the wall right of it. Rays that meet nothing add nothing. The 25 shares sum to `gloss`, but on top of the
  paint: 0.8 + 0.35 is 1.15, so where the mirrored spot is lit the side can send back up to 15 % more than a real
  one could (1.08 with this white wall). It is a strong reflection, not a measured one; the table is for that strength.
- **The test's numbers.** The Python copy was run again: 772 of 772 read and 2 wrong when matt, 394 read and 220 wrong when
  glossy. The limits (95 %, 2 %, over 100, a quarter) are far from them. No noise and no random number, so it cannot flake.
- **How long.** `lumap-vision` is built with `opt-level = 2` for tests, so "unoptimised" above is wrong. One such scan takes
  4.1 s in the lane's log (`a_camera_without_faults_finds_the_sides_within_a_pixel`). The mirrored rays about double or triple
  the samples a photo adds up, so expect 8 to 12 s for the test's two scans. An estimate.
- **Fixed:** the last assertion now says to turn it round if the fault is mended. The check that was decided on only marks
  readings and leaves them in the map, so it would have left this test green: the test's comment and
  `wide-stripes-swing-alike` now say to count the unmarked ones.
- `todo.py check` passes; every file is under 1000 lines; `exposure::solve`, `Solver`, `GrayCode::axes` and
  `Decoder::finish` are not touched.

The lane should run `cargo nextest run -p lumap-vision scan_bench graycode closeup trouble doubt merge exposure`, look at the
numbers `a_glossy_side_is_read` prints (`--no-capture`), and correct the table in `one-scan.md` if they differ.

Verdict: ready for the lane, with doubts (whether the real decoder reads the glossy side as the Python copy does; the first run says)
