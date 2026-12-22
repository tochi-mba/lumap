---
id: the-phones-focal-length
title: The focal length two scans measure is kept with the scan and used for shapes
status: open
priority: 1
area: scan
files: [crates/lumap-vision/src/calib/focal.rs, crates/lumap-session/src/scan/data.rs, crates/lumap-session/src/scan/compare.rs, crates/lumap-session/src/scan/surface/mod.rs]
depends: []
added: 2026-12-15
---
Written, not built (docs/plans/untested/the-phones-focal-length.md): the measurement itself.
`stereo_pose::same_camera` (maths in crates/lumap-vision/src/calib/focal.rs) gives the focal
length and its error from two scans between which the camera turned and the projector did not;
`NotKnown::SameSpot` carries it, and the line under the walkaround's room map says it. Nothing
keeps it or uses it.

What is left, in this order:

0. **Refuse a moved projector better, before anything keeps or uses the number.** The second
   reading's simulation (last point of the list below) found answers up to 19 % off with a stated
   error of 1 %. Until that is mended no per cent is shown on screen, and steps 1, 3 and 5 must
   not trust the error.
1. **Keep it with the scan.** An optional `focal` (px, error, where from) in `ScanInfo`
   (crates/lumap-session/src/scan/data.rs), serde default, so `scan.toml` gains a field. That is a
   saved file: build and review it, do not write it first. `reorient.rs` turns it along (a cut
   leaves the pixels' size alone; a scaled picture scales it).
2. **Measure it when a room is scanned again.** The thread in
   crates/lumap-session/src/scan/compare.rs has the old and the new scan of each projector: call
   `same_camera` there when both scans' `stats.camera` and `camera_size` agree. It only runs for a
   projector that has surfaces; a rescan without any needs it too.
3. **Use it.** `surface_wall_basis` (crates/lumap-session/src/scan/surface/mod.rs) and
   crates/lumap-session/src/outline_surface/shape.rs give `CameraIntrinsics::with_lens` `None` for
   the focal length: give them the scan's.
4. **Add the guess and the right angle by their errors.** `refine_focal_from_levels`
   (crates/lumap-vision/src/calib/directions.rs) joins the guess (15 %) with pairs of level
   directions 60 to 120 degrees apart (1 degree for "is it really square"), but nothing outside its
   tests calls `polish_directions`, and one pair alone may pull it more than 2 errors from the
   guess, which it must not: a real pair gave 763 for 911. Join the turned phone's to it.
5. **Say it** (crates/lumap-app/src/editor/panels/scan/done.rs), in plain words, never "focal
   length":
   - While only the guess is known, sizes and true shapes say **about**.
   - After a second scan with the phone turned: "lumap now knows this camera's lens. Sizes are
     right to about 3 %."
   - Refused with `NotKnown::Disagree`: nothing alarming and nothing changes. In the scan's
     details only: "The projector or the zoom changed between the two scans, so the lens was not
     measured."
   - In the scan's details: "Lens: 911 px, +/- 1.3 %, from a turned phone". Text, no colour.

Found out on 2026-12-22 in a small simulation (numpy, not lumap's code; [sim]):

- "Accept only if the misfit is under 1 per pair" does not hold a moved projector back by itself.
  A projector that turned 10 px looks almost like a camera that moved a few millimetres: with 0.1
  px of noise the misfit rose from 0.10 to only 0.12 to 0.34 px while the focal length went off by
  up to 8 %, and a 5 % zoom did the same. So the projector's shift and the zoom are fitted as well,
  and the misfit is judged against the readings' own noise.
- With noise of 0.05 to 0.2 px, random turns of 3 to 10 degrees and answers let through up to an
  error of 3 % (one sigma; the code stops at 1.5 %), about six in ten pairs gave an
  answer, half of them within 0.7 %. One in ten to one in eight pairs with a moved projector still
  gave one, mostly within 2 % and at worst 5 % off: small noise is what protects.
- The second reading put the code's own limits (1.5 %) through 200 random pairs of each kind.
  Nothing moved: 102 answers, 2 further off than their stated per cent, at worst 2.8 %. Projector
  moved 3, 5 and 10 px: 36, 21 and 14 answers, of which 5, 6 and 5 further off than stated, at
  worst 19 %, 6 % and 9 %. Zoom 2 % and 5 %: 7 answers, 3 too far off, and 1, too far off. Two
  other cameras: none. `UNSURE` at 0.007 with `MISFIT` at 1.0 and `CHANGED` at 1.5 left 1 bad
  answer of 13 there, and 50 answers where nothing moved: a hint, chosen on the same pairs.
- One flat wall fits any focal length while the fit claims 0.2 %; it is refused beforehand.
- A turn to the side with a move to the side says little (3 to 6 %); a move up or down says a lot.

`lenses-remembered` is still open: until it is done, keep the number with the scan, not with the
camera. `lens-from-two-scans-on-one-spot` asks for the same measurement; what it has beyond this
is the test over 50 noise seeds. `square-on-wall-focal-error-3pct-at-60deg` is the test that shows
what a wrong focal costs.

Done when: a session test scans a drawn room twice through the real scan road, the second with the
camera turned, and reads the number from the scan and the sentence on the finish sheet's data; it
survives saving and loading; a surface on a side wall is squared with it. On the wall: scan,
nudge the phone, scan again; the second scan says the lens is known within 3 %.

Marks: [code] read in the source, [real] measured on saved scans of one room with one phone and one
projector, [sim] a small simulation. [real]: two scans, 7 degrees apart, one answer from nine
starts: 911 +/- 1.3 %. A face's width to height goes off by about `sin^2(turn) x error`.

## Docs & ADRs to update

- `docs/rig/scan-details.md`, "How wide the camera sees": it says the number is not used yet.
- `docs/rig/scan.md`: the tip "nudge the phone and scan again".
- `docs/plans/one-scan.md`: the status line.
- An ADR in `docs/adr/`: why the projector's shift and the zoom are fitted as well. Not written
  yet, since a number taken by two branches at once is refused.
- `docs/reference/whats-new/0-17.md` and `CHANGELOG.md`; a try-out card in `tryout/`.

Note (2026-12-22, w4/the-phones-focal-length): Written 2026-12-22, not built or run: see docs/plans/untested/the-phones-focal-length.md
