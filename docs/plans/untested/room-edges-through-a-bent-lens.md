# room-edges-through-a-bent-lens

Written, not built or run.

## Files changed

- `crates/lumap-vision/src/room_features/segments.rs`: `find` takes the camera's lens. Each ridge
  pixel is straightened with it before pixels are gathered, fitted and merged.
- `crates/lumap-vision/src/room_features/mod.rs`: `Scanned::lens`, and `bent` / `straight` to go
  between the straightened picture and the camera's own. What leaves (`RoomFeature::seen`, the
  places names come from) is in the camera's own pixels, as before.
- `crates/lumap-vision/src/room_features/evidence.rs`, `clutter.rs`: the photo and the map are read
  along the arc as it lies in the photo.
- `crates/lumap-vision/src/room_features/tests.rs`: three tests.
- `crates/lumap-vision/src/testroom.rs`: `DrawnRoom::scan_through(&lens)` and
  `DrawnRoom::high_shelf()`.
- `crates/lumap-session/src/scan/room_edges.rs`: hands over `ScanData::lens()`; one test.
- `docs/plans/one-scan.md`: one point under "Edges worth lighting".

## Tests written

`cargo nextest run -p lumap-vision room_features`:

- `a_long_edge_a_wide_lens_bends_is_one_straight_edge_once_the_lens_is_known` (in `segments.rs`)
- `a_room_seen_through_a_wide_lens_gives_the_same_edges_with_the_same_ends`: seven rooms, `k1` 0.03
- `a_long_shelf_a_wide_lens_bends_stops_short_when_the_lens_is_not_known`: guards the test above;
  it shows that the high shelf is a room where the lens matters
- `a_lens_that_bends_nothing_changes_nothing`: no lens and a lens of no bend give equal lists.
  That no lens gives today's edges is held by the older
  `real_edges_are_found_with_both_ends_and_nothing_is_invented`, whose rooms have none.

`cargo nextest run -p lumap-session the_edges_are_found_through_the_lens_the_scan_knows`:
goes red if `lens: self.lens()` in `room_edges.rs` is made `lens: None`.

Also run, because `scan` now goes through `scan_through`: `cargo nextest run -p lumap-vision testroom`
and `cargo nextest run -p lumap-session room_edges`.

A throwaway Python copy of `find` and `merge` (not of the evidence, and not lumap) was run on
the first test's photo and on a drawn strip like the high shelf. With the lens: one edge, 877 of 880 px and 853 of
856 px. Without: 535 + 369 px, and 574 + 304 px.

## To check by hand in the app

Open a show whose scan has a `lens` in `scan.toml`, reload the scan, and look at the edges in the
Library's list: a long shelf near the border of the photo is one entry and its light reaches both ends.

## To check on the real rig

Scan with a phone's wide camera with a long shelf along the top of its picture, and light it.

## Least sure of

- `SAME_END` (12 projector px) is reasoned: a camera pixel is 2 to 2.5 projector px in these rooms,
  and where the light ends is read in steps of 2 camera px. The doorpost whose top
  the frame's shadow crosses (43 px off already) is the likeliest to move further.
- That the high shelf is found and vouched for at all, with and without the lens: its edges were
  simulated, its depth evidence was not.
- That no lensed room vouches for an invented edge: asserted, not simulated.
- A scan of a drawn room built in `lumap-session` fits its own lens; if it fits a small false one,
  existing session tests on drawn rooms now see edges straightened by it.

## Left on the to-do

- Run the saved scans again and write the figures into `docs/plans/one-scan.md`: they are not in the
  repository.
- `RoomFeature::seen` still has four corners, so on the photo its long sides are straight lines
  between the right ends; the shelf's middle bows a few pixels away from them. The light on the
  wall is not affected.
- The to-do's "up to 25 camera pixels" is how far the lens moves a corner, not how far a line bows.
  With `k1` 0.03 a full-width line bows at most about 8 px in a 960 px photo (16 in 1920), and about
  1 px in the rooms that were already drawn, which should pass without the change (worked out, not run). Hence `high_shelf`.

## Changelog line

A long shelf near the border of a wide-angle phone's picture is found as one edge with both its ends, instead of breaking in two.
