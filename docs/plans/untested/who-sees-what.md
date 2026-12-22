# Who sees what (who-sees-what)

Written 2026-12-22 by reading. Not built, not run, no test run. Site docs and the glossary page not
regenerated: run `cargo xtask docs` (docs/terms.json has a new entry).

Only the map on Rig's Camera card, from the last scan. No people, no Whole room switch, no light on
the wall.

## Files changed

- `crates/lumap-app/src/editor/panels/steps/who_sees.rs` (new): the section, its map and its words.
- `panels/steps/mod.rs`, `camera.rs` (one line each) and `camera_slots.rs` (the field `who_sees_only`).
- `crates/lumap-app/src/editor/ui_tests/multicam_map_tests.rs`: three tests and two helpers.
- `docs/rig/several-cameras.md`, `docs/terms.json`, `CHANGELOG.md`, `todo/who-sees-what.md`.

## Tests written

- `cargo nextest run -p lumap-app --all-features -E 'test(/who_sees::tests/)'`: the words for each
  third and for how much a camera sees.
- `cargo nextest run -p lumap-app --all-features -E 'test(/the_camera_card_says_where_one_camera|a_second_camera_fills_the_map|without_a_scan_the_camera_card/)'`
- The Camera card is longer now, so run its neighbours too:
  `-E 'test(/multicam_|camera_tests|sees_tests|rig_menu_tests|scan_first_tests|layout_tests|picture/)'`

## To check by hand in the app

- Rig with no scan, one scanned camera, then two: the lines meet from box to box and cross where both see.
- A narrow window and large text: the map shrinks, the names wrap.
- Press a camera's name, then again; then remove that camera while it is chosen.

## To check on the real rig

- The grey part against the wall: hold a hand there and see that no camera effect answers.
- That a good scan says "all" or "nearly all of the picture", not 90-something percent.

## Least sure of

- That it compiles.
- The thresholds in `who_sees.rs` (a box counts when half its 16 places are readings; 95% is "nearly all";
  a third is "most of it" from 75%, mentioned from 10%) are chosen, not measured.
- The UI tests' drawn scan is 32 x 24 pixels; how far `ProjectorMap::invert` counts pixels beside a
  reading as read was worked out by hand, not run.
- "Good for knowing who is there" is the to-do's wording. The limit is `STEER_LAG_MAX_SECS`, which the
  code applies against the quickest camera, not to a camera on its own.
- The boxes are worked out every frame the card is open (a few thousand lookups a camera), not kept.
- A disabled projector, or one without a scan while another has one, is left out without a word.

## Left on the to-do

Items 2 to 7 of `todo/who-sees-what.md`.

## Second reading

By an agent that did not write it. Read, not built or run; only `rustfmt --check` (edition 2021, as
the repository has it) was run.

Checked:

- What the numbers count. `ProjectorMap` (`lumap-vision/src/correspondence.rs`) has one entry for each
  *projector* pixel, and `reading` leaves out what was filled in or guessed. So the share and the
  thirds are shares of the projector's picture, not of the camera's, and "no camera" is every camera's
  boxes put together. An extra camera is read from its own map, never the main one's.
- The drawn 32 x 24 scan, worked out again. Main, 12 columns read: a pixel counts as read up to 3
  steps from a reading (384 pixels with a value, 288 read: 1.5 x 1.155 rounds up to 2, plus 1), so
  columns 0 to 14; box 7 (pixels 14 and 15) is half read and counts: 8 of 16 boxes across, "about
  50%", and the right third is wholly unseen. Side: columns 6 to 31 and 16 of 24 rows read, reach 4,
  so columns 2 to 31 and every row: 15 of 16 boxes across, "about 94%". Together all of it. The tests'
  sentences hold. "About 44%" would be 7 of 16 across; no test says it.
- Cameras differ by the direction of the lines and by name; Signal is the only colour, the unseen part
  is plain grey. From the fifth camera on a direction comes round again: press a name to tell them.
- Cost a frame, with the card open: 16 x 144 = 2304 single lookups a camera and projector, plus each
  surface's outline (`room_canvas::outline`), whatever the size of the scan. Nothing walks the scan, so
  nothing needs keeping.
- Names, signatures, visibility, borrows, the struct literals, the test helpers; no file over 1000
  lines; the edits in `camera.rs`, `camera_slots.rs` and `mod.rs` are one or two added lines each.
- Only egui widgets on the Rig page: nothing reaches an output's draw list, Blackout, the show file or
  the disk. No part belongs to the kinds that must be built before landing.

Fixed (`who_sees.rs`, with tests):

- "No camera sees this picture" and "Right third: no camera sees this" were said from three quarters
  unseen, so they could stand beside "Phone sees about 20% of the picture". They now mean none at all;
  from three quarters it says "no camera sees most of it".
- "Sees all of the picture" was said from 95%. That is now "nearly all"; "all" is all.
- When the scan has nothing from any camera there is now (the camera was changed or turned), the map
  was all grey and said that no camera sees the picture, which nobody knows. Now only "The last scan has
  nothing from ... Scan again to know."
- That sentence did not name a camera turned since the scan, which the scan drops too (`eyes.rs`).
- *Add camera* offers the name "Second view" every time, so two cameras could have the same button and
  the same sentence. The later ones are numbered here.
- The guide: grey is also where no camera could read the scan (a shiny patch), as `reading` has it.

Doubts:

- An extra Wi-Fi camera whose key is a `wificam://` one (a protocol, adapter, wake-up address or user
  name is set) is never found in a scan: `lumap-session/src/scan/multicam.rs`, `finish`, writes
  `device_name()` (the plain address) and `scan/eyes.rs`, `is_camera`, compares it with `hub_key()`. So
  the section says "nothing from ..." after every scan. It is older than this change and also keeps
  that camera from placing anything on the wall, so it wants a fix of its own, not one here.
- "Too late to follow a hand": the 0.5 s is `vision_clock.rs`'s rule against the *quickest* camera, and
  no running code uses that clock yet. A show with one late camera does follow hands by it, late. The
  sentence is advice, true in use, not something lumap enforces.
- An extra camera whose lag is only in its saved view (`camera_slots.rs`, `slot_lag`) shows a lag on
  its row and no "behind" sentence here.
- A camera the scan has nothing from may see what is called unseen; the sentence about it says to scan.

Verdict: **ready to build**. `cargo xtask docs` is still to be run.
