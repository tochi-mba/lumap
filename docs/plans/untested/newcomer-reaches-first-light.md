# newcomer-reaches-first-light

Written 2026-12-22. No cargo command was run. The site checks that need no cargo were run and pass.

## Files changed

- `crates/lumap-app/src/editor/help_topics.rs`: `FIRST_SHOW_TARGET` is now `first_light::GUIDE`
  (`get-started/first-light.md`), so the welcome link and the command palette's "Open the first-show
  tutorial" both open that page. One new test, and more asked of an existing one.
- `README.md`: "New here?" near the top, and the line that sent new people to The window.
- `site/index.html`: one sentence and a link in the hero, above the buttons.
- `docs/get-started/window.md`: "Built-in help" says what the app does. Party now is "above the three
  paths", not "at the top", because the Light up my wall card can stand over it.
- `tryout/contextual-help-and-offline-docs.md`: the menu item is *Help for this*, and the guide no longer
  says that F1 jumps to a page.
- `tests/site/test_landing.py`: one new test.
- `CHANGELOG.md`, `todo/newcomer-reaches-first-light.md`.

## Tests written

- `the_newcomers_link_asks_for_the_first_light_page` (new): clicks the welcome button with no projector
  window open and reads the address the app asked egui to open.
- `palette_start_and_settings_help_entries_obey_projector_safety` (more asked of it): with a projector
  window open, the sheet names the page each link leads to.
  Both: `cargo nextest run -p lumap-app --all-features -E 'test(/help_topics/)'`
- `test_a_new_person_is_sent_to_light_up_my_wall_before_anything_else` (new):
  `python3 -m pytest -q tests/site`

The lead must also run `cargo xtask docs` (window.md changed; commit `site/`), then
`cargo xtask check-site-docs`, `cargo xtask check-docs` and `cargo xtask check-em-dashes`.

## To check by hand in the app

- On the welcome screen, press **New here? Follow the first show**: the page "Light up your wall" opens.
- Read "Built-in help" in window.md with the app open: the `?` after the tabs, **Menu > Help**, a
  right-click on a slider, `F1` in the editor and on a page of Light up my wall.
- Look at the top of the website at a phone's width.

## To check on the real rig

Nothing.

## Least sure of

- `the_newcomers_link_asks_for_the_first_light_page` reads the commands of the last frame after one
  `step()`, as `copied_by` in `companion_studio_tests.rs` does. If the click lands a frame later, the list
  is empty and the test fails.
- That test needs no `docs` folder beside the test program (`target/debug/deps/docs`). With one there, the
  app would start the real opener instead. No build step was seen to make one.
- The sheet and the link's tooltip both hold the address, so the sheet assertions could match either. Both
  come from the same target.
- The names check of `check-site-docs` was not run. The bold names in the new text were looked up by hand.

## Left on the to-do

Terms and card help for this round, "Why?" on every error with its check, the missing troubleshooting
entries and one missing go-live line. The to-do is rewritten to these.

## Second reading

Read 2026-12-22 against the source, by an agent that did not write it. No cargo command was run.

**Verdict: ready for the lane.**

Checked: `first_light::GUIDE` is `pub` in a `pub mod` (`panels/first_light.rs` line 29), is
`get-started/first-light.md`, is in `docs/nav.json`, and has the form `online_url` takes.
`every_help_topic_and_term_resolves_to_valid_page_and_heading` already holds `FIRST_SHOW_TARGET` to that.

Fixed, in `crates/lumap-app/src/editor/help_topics.rs`:

- `local_docs_dir` gives `None` under `cfg!(test)`, as `editor/flight.rs` does for the file manager. So
  no unit test of this crate can start a browser for a guide page, whatever folder stands beside the test
  program. The second doubt under "Least sure of" is gone.
- The new test's comment says why one `step()` is right: in `egui_kittest` 0.37 a click queues three
  events, `step` runs a frame for each, and the output kept is that of the release. `run()` could run more
  frames and lose the command. The first doubt is gone too, by reading.

Whether each test fails without the change:

- `the_newcomers_link_asks_for_the_first_light_page`: yes. The old target gives
  `docs/get-started/window.html#the-welcome-screen`.
- `palette_start_and_settings_help_entries_obey_projector_safety`: yes, at the welcome link, and at the
  palette's tutorial line. Its two other pages did not change.
- `test_a_new_person_is_sent_to_light_up_my_wall_before_anything_else`: yes. "New here?" was not in the hero.

The guide, against the code: the `?` after the tabs (`panels/shell.rs` 199), the first line of Menu > Help
(693), Show keyboard shortcuts (730), Help for this (`panels/param_menu.rs` 350), F1 and `?`
(`shortcuts.rs` 342, 348, 447, 662), the tips of Light up my wall (`shortcuts.rs` 313), the copy beside
the app or the website, the sheet and the greyed links (`help_topics.rs`, `open_target` and
`help_link_button`). All true.

Names, by the rules of `docs_labels.rs` and `site_docs/names.rs`, by hand: every bold name in the new text
is on a screen and is a term or already in `docs/ordinary-names.txt`. No line there has to be added or
deleted for this change.

Run and passed: `python3 scripts/check_site.py`, `python3 -m pytest -q tests/site` (27),
`node --test tests/site/*.test.mjs` (68), `python3 scripts/tryout.py check`, `python3 scripts/todo.py check`,
`rustfmt --check` on the file.

For the lead: `todo/help-f1-opens-the-page-you-are-on.md` still says that window.md promises F1 jumps to
the guide page. That is no longer so. `site/docs/get-started/window.html` is stale until `cargo xtask docs`.
