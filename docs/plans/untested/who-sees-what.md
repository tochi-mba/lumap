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
- That a good scan says "all of the picture", not 90-something percent.

## Least sure of

- That it compiles.
- The thresholds in `who_sees.rs` (a box counts when half its 16 places are readings; 95% is all; a
  third is unseen from 75%, mentioned from 10%) are chosen, not measured.
- The UI tests' drawn scan is 32 x 24 pixels; how far `ProjectorMap::invert` counts pixels beside a
  reading as read was worked out by hand, not run.
- "Good for knowing who is there" is the to-do's wording. The limit is `STEER_LAG_MAX_SECS`, which the
  code applies against the quickest camera, not to a camera on its own.
- The boxes are worked out every frame the card is open (a few thousand lookups a camera), not kept.
- A disabled projector, or one without a scan while another has one, is left out without a word.

## Left on the to-do

Items 2 to 7 of `todo/who-sees-what.md`.
