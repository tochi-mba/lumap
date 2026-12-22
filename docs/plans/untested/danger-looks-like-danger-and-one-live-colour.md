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

- Show mode from across a dark room: a bad frame rate has a triangle or a crossed circle in front
  of it now, not a colour.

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

## Second reading

2026-12-22, by an agent that did not write it. Read, not built; no cargo command was run.

**Checked.** No user of a removed name is left in `crates/`, `xtask/` or the guide. The calls of
`caution`, `fault`, `notice`, `danger`, `danger_button`, `danger_button_small` and `named_danger` in
the diff were read against the definitions, and what they rely on against the sources of egui
0.37.0, accesskit_consumer 0.39.2 and kittest 0.5.0. Imports were compared by script; rustfmt is
clean; no file is over 1000 lines (`day_strip.rs` has 998, `map_views.rs` 994).

- *Names.* The icon is painted, "Done", "Careful" and "Could not" go into the description, and the
  name stays the exact words: kittest matches a label by its value, so exact lookups still match.
- *Red buttons.* Label, name, question first, enabled state and effect are as before. Three (a layer
  and a piece in Ambient, a camera) are named by `theme::named` in place of `widget_info`: same name.
  All are a little wider, being in the strong face.
- *Blackout.* Only colour arguments changed in `shell.rs`; `bus.rs` is untouched.
- *Wrapping.* Each place that lost `Label::wrap()` is in a column or a frame in one, where a label
  wraps by itself. None is in a plain row.

**Fixed.** Show mode's status line had lost its warning: busy was plain white and only slow was
lime. It has the crossed circle and the triangle now, as the status bar does (`show_mode.rs`).
`docs/STYLE.md` said red means one thing in the whole app; that holds for buttons.

**Doubts.**

1. *Tooltips are no longer read out.* egui makes a tooltip the description only when there is none
   (`Response::describe_for_accessibility`), and `said.rs` has already put "Careful" there. A screen
   reader loses the reason at: `status_bar.rs` (no graphics card, video behind, slow look),
   `show_mode.rs` (the numbers), `trouble_marks.rs`, `content.rs`, `content_drop.rs`,
   `ambient/pieces.rs`, `scan/done.rs` (two), `start.rs` and `assistant.rs`. No test looks. The cure
   is one function in `said.rs` that takes the tooltip and sets "Careful: {tooltip}".
2. *Status bar.* It is a plain row, which does not wrap. Each warning is 17 points wider, on top of
   the pills' icons. Look at it at the narrowest width with two warnings at once.
3. *Live was added where nothing is removed.* `canvas.rs` and `done.rs` paint what a scan did not
   reach in live, so the tags *Shadows* and *AI zones* now have one colour.
4. *Hues left.* `map_views.rs` (`draw_aux_hatch`) still has the old blue as numbers, and
   `content_edges_photo.rs` has `LIT`.
5. *Site pages are stale.* Five guides changed; `check-site-docs` fails until `cargo xtask docs`.

**D8 and `surface_accents`.** D8 says signal and live stay the only colours, and that warnings and
information are said with words and an icon. Read to the letter that forbids the six hues; its second
half, and the question it answers, are about colours with a meaning. It does not name them, so it
does not settle them. Left alone; the lead or the owner should say.

**Landing.** Land it whole, after the branches below. Keeping the constants for a while helps little:
`notice` has a new signature that they do not cover, and in a program crate a constant nobody uses
is a dead-code error, so they would need an `allow`. Merged on paper with every other branch:

- Merges cleanly and then does not compile: `worktree-agent-a4c1d7a6f68859123`, `steps/record.rs`,
  two `WARNING` labels (`caution`); `worktree-agent-aae670c9211bdd321`, `panels/pack.rs`, three
  `notice` calls (`DANGER` is `Notice::Wrong`, `SIGNAL` is `Notice::Done`).
- Conflicts because of this change: `worktree-agent-a34b388e72d1aedc3` (`scan/done.rs`, whose import
  has `INFO`, `OVERLAY_CLUTTER`, `OVERLAY_SHADOW`), `worktree-agent-a656ad9b62f03f19a` (`film_kit.rs`
  with `DANGER_FG`, and `theme.rs`), `worktree-agent-a30eca523b90f0b49` (`lab_pill.rs`).
- Second readings whose first commit is in the base already conflict too: `focus.rs`, `assistant.rs`,
  `camera_pill.rs`, `show_mode.rs`, `status_bar.rs`.

`shell.rs` draws Blackout, which is never written first: build this and run
`blackout_is_put_on_and_ended_from_one_place` before it lands.

**Verdict: ready to build**, not to land. Doubt 1 should be cured first or written on the to-do.
