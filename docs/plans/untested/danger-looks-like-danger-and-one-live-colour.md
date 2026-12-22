# danger-looks-like-danger-and-one-live-colour

Written 2026-12-22. Not compiled, not run.

## Files changed

- `crates/lumap-app/src/theme.rs`, `theme/primitives.rs`, `theme/icons.rs`, `theme/said.rs` (new):
  `WARNING`, `DANGER`, `DANGER_FG`, `INFO` and two unused overlay colours are gone. `caution` and
  `fault` are labels behind a painted triangle or crossed circle; `notice` takes a `Notice` (what it
  means) in place of a colour. `danger` and `danger_button_small` are new. A pill that warns has an
  icon. `Icon::Info` is new.
- About 110 files under `crates/lumap-app/src/editor/`: the colours above became `caution`, `fault`,
  a `Notice`, or a neutral tone; failure messages that were in live became `fault`; about 40 buttons
  that delete, remove, clear or forget became danger buttons. Labels, accessible names, questions
  asked first and what each button does are the same.
- `panels/shell.rs`: *Blackout* and *End blackout* only take another colour. `panels/shell_chrome.rs`:
  the wall's line, the note about last night and the error toast use the new labels.
  `panels/steps/bus.rs` is unchanged: it was live already.
- `docs/STYLE.md` and five guide pages that named a colour; `CHANGELOG.md`. Site docs not
  regenerated. Pictures not rendered again.

## Tests written

- `cargo nextest run -p lumap-app --all-features -E 'test(/theme::said::tests/)'`:
  `a_message_keeps_its_words_as_its_name_and_says_what_it_is`,
  `the_icon_stands_in_front_of_the_words_in_a_column_and_in_a_wrapped_row`
- `cargo nextest run -p lumap-app --all-features -E 'test(/theme::/)'`:
  `signal_and_live_are_the_only_colours_that_mean_something`,
  `a_danger_button_is_outlined_in_the_live_colour_in_both_sizes`. Changed because they named a
  colour that is gone: the contrast tests in `theme/tests.rs`, and the button used in
  `theme/focus.rs`.
- `cargo nextest run -p lumap-app --all-features -E 'test(/delete_selected_is_in_the_live_colour/)'`
- `cargo nextest run -p lumap-app --all-features -E 'test(/the_window_says_done_or_could_not/)'`
- Already there, and presses both: `cargo nextest run -p lumap-app --all-features -E
  'test(/blackout_is_put_on_and_ended_from_one_place/)'`
- Then all of `cargo nextest run -p lumap-app --all-features`: the change is wide. After it
  `cargo xtask docs`, `cargo xtask check-docs`, `cargo xtask check-site-docs`.

## To check by hand in the app

- The icon sits level with the first line in a long message that wraps, in a narrow panel, and in a
  row beside a button.
- A row of small danger buttons (cue list, pads, zones) is not too loud, and rows keep their height.
- The status bar with a warning in it, and the go-live check's triangles.
- The pills with an icon at the top bar's narrowest width.
- Room effect tiles and the blend curve: what was blue is now grey or white.

## To check on the real rig

- Show mode from across a dark room: the frame rate no longer changes colour when it is bad.

## Least sure of

- Nothing was compiled over about 120 files. Unused imports were looked for with a script.
- egui's `Label` inside a wrapped row sets its own first indent, so there the icon is a thing of its
  own before the words. A long message in such a row may leave the icon at the end of a line.
- Some messages were `Label::wrap()`; `caution` and `fault` follow the layout instead. In a plain
  row that does not wrap they could be wider than before.
- The accesskit description is set after the label is added; `Response::on_hover_text` is taken not
  to write over it.
- Tests that look for a colour or an exact width in a panel were searched for by name only.
- The six projector outline colours (`surface_accents`) were kept: they tell projectors apart and
  say nothing else.

## Left on the to-do

The xtask check, toast time, live marks on pictures, one verb each, one ellipsis form, errors with
no next step, names, and the pictures.
