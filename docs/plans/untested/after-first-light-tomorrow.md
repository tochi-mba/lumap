# after-first-light-tomorrow

Written 2026-12-22. Nothing here was compiled or run; only `rustfmt` and `todo.py check` were.

## Files changed

- `crates/lumap-app/src/editor/panels/first_light/words.rs`: the last page says how to see the
  show tomorrow.
- `crates/lumap-app/src/editor/panels/output_pill.rs`: *Wall: off* and *Wall: on*, the display in
  the hover text; `label()` gives a `&'static str`.
- `crates/lumap-app/src/editor/panels/shell_chrome.rs`, `panels/steps/camera.rs`,
  `panels/steps/camera_slots.rs`: *Go to Rig* on an error that speaks of a camera brings the
  Camera card into view.
- `crates/lumap-app/src/editor/panels/steps/camera_scan.rs`, `editor/frame_actions.rs`: *Scan my
  room* on an empty show says what is missing, and Rig's scan card has the button that adds a
  projector and then offers the scan.
- `crates/lumap-session/src/settings.rs`, `panels/start.rs`, `panels/mod.rs`,
  `frame_actions.rs`: *Start fresh instead* is kept in the settings (`last_night_hidden`).
- Tests: `ui_tests/after_first_light_tests.rs` (new), `ui_tests/mod.rs`, `panels/start/tests.rs`.
  `layout_tests.rs`, `show_tests.rs` and `param_menu_tests.rs` had the pill's old words.
- `docs/get-started/top-bar.md`, `docs/reference/troubleshooting.md`,
  `docs/ambient/after-a-restart.md`, `docs/terms.json`, three sheets in `tryout/`, `CHANGELOG.md`.
  The site docs are not regenerated.

## Tests written

- `cargo nextest run -p lumap-app --all-features -E 'test(/after_first_light_tests/)'`
  - `the_last_page_says_how_to_see_it_tomorrow_and_that_lights_the_wall`
  - `without_a_projector_the_last_page_names_recent_shows_and_no_wall`
  - `start_fresh_instead_is_still_chosen_after_a_restart`
  - `scan_my_room_on_an_empty_show_asks_for_a_projector_and_then_offers_the_scan`
  - `go_to_rig_on_a_camera_error_lands_on_the_camera_card`
  - `go_to_rig_on_a_projector_error_still_opens_the_stage`
- `cargo nextest run -p lumap-app --all-features -E 'test(/the_pill_says_wall_on_or_off/)'`
- Changed or touched by it:
  `cargo nextest run -p lumap-app --all-features -E 'test(/first_light|layout_tests|show_tests|param_menu_tests|start_page|start::tests|missing_step|setup_tests|every_control|scan_first/)'`
  and `cargo nextest run -p lumap-session --all-features -E 'test(/settings/)'`

## To check by hand in the app

- The last page of first light at 800x500: all of its words and both buttons show without
  scrolling.
- *Go to Rig* on "There is no camera..." ends on the Camera card, at the top of the left panel.
- The pill in a narrow window, and its hover text.

## To check on the real rig

- Finish first light, close lumap, open it, press *Put last night's show back on the wall*: the
  same picture is on the wall.

## Least sure of

- That a scroll asked for in the first frame of Rig reaches the Camera card, and that at 1280x620
  the card starts below the fold (the test asserts that it does).
- That `missing::row` on the scan card does not upset a test of Rig with no projector.
- That an error with the word "camera" is always put right on the Camera card. All messages with
  "in Rig" were read by searching for them, not their callers.
- That the last page's two or three lines fit at 800x500 (counted, not measured).
- `last_night_hidden` hides one snapshot, by its time. Closing lumap with a show open writes a new
  snapshot, so the card comes back then; that is meant.

## Left on the to-do

*Play it on the wall now*, *Put it on the wall?* and Save's name and folder: they light a projector
or write a show file, which is never written first. Also *Scan my room* over the untouched demo,
the line `Output: Off` in `docs/ordinary-names.txt` (`check-site-docs` fails until it is deleted)
and `docs/get-started/first-light.md`: both files are another crew's now.
