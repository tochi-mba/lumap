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
