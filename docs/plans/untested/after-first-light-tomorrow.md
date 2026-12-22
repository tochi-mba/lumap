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
  - `go_to_rig_on_a_projector_error_opens_the_stage_from_the_welcome_page`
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

## Second reading

By an agent that did not write it. Read, not built or run; only `rustfmt --check` was run.

Checked:

- `last_night_hidden` is an `Option` with a serde default, left out of the file when unset; the
  settings type refuses no unknown field, so older and newer files both load. Every `Settings { .. }`
  literal in the workspace ends in `..Settings::default()`, and `Default` has the new field. It is
  not a show-file change and needs no migration.
- Names, signatures, visibility and borrows of everything called, and the test helpers. No file is
  over 1000 lines: `panels/mod.rs` is at 999, so the next line there needs a split first.
- `Output: Off` and `LIVE: Disp`: no user left in the crates, the guide's Markdown, `docs/terms.json`
  or `tryout/`. Left: `docs/ordinary-names.txt:1379`, the line `Output: Off` (delete it), and the made
  pages `site/docs/get-started/top-bar.html`, `site/docs/reference/troubleshooting.html` and
  `site/docs/search.json` (`cargo xtask docs`). `docs/plans/lumap-2.0-overhaul.md:40` is an old
  drawing and stays.
- `panels/start.rs`: four small places, all about the hidden card.
- Nothing here opens a projector window, touches Blackout or writes a show file. No part has to be
  built before it lands; the settings field is the nearest to that, and only adds.

Fixed:

- *Go to Rig* pressed on the welcome page changed the workspace behind it and stayed there
  (`shell_chrome.rs`, `error_toast`; the projector's half did so before this change too). It now
  leaves the welcome page, and the projector test starts there.

Doubts, for the proving lane:

- `shell_chrome.rs`, `error_toast`: the choice goes by the word "camera" in the message. An error
  about something else that mentions a camera lands on the Camera card.
- `steps/camera.rs`, `card`: `bring_card` stays set while the card is not drawn, so the scroll can
  come later than the press.
- `ui_tests/after_first_light_tests.rs`, the camera test: that the card starts below the fold at
  1280x620 and has come to rest after 30 steps is layout, only a run tells.
- `steps/camera_scan.rs`, `section`: with no projector, Rig shows *Add a projector* twice, close
  together. Both work; only the new one offers the scan afterwards.

Verdict: ready to build.
